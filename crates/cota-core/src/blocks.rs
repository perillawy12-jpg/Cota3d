//! Bloques y referencias externas del proyecto.
use crate::cad::{Aff, AttDef, Attrib, BlockDef, Entity, Geometry, Insert, Layer};
use crate::geom::P2;
use crate::project::Project;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

/// Referencia externa: otro dibujo que se ve en su sitio sin copiarlo dentro del proyecto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Xref {
    pub id: u64,
    pub name: String,
    pub path: String,
    #[serde(default = "yes")]
    pub visible: bool,
    pub place: Aff,
    /// Contenido leído del archivo: no se guarda con el proyecto.
    #[serde(skip)]
    pub data: Option<Arc<XrefData>>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Default, PartialEq)]
pub struct XrefData {
    pub layers: Vec<Layer>,
    /// En coordenadas del archivo y con sus propios nombres de capa.
    pub entities: Vec<Entity>,
    /// Referencias que a su vez tiene ese archivo y que no se cargan.
    pub nested: Vec<String>,
}

/// Lee un dibujo (.cota o .dxf) para usarlo como referencia.
pub fn read_xref(bytes: &[u8], cota: bool) -> Result<XrefData, String> {
    let dxf;
    let b = if cota {
        dxf = Project::from_json(&crate::points::decode_text(bytes))?.export_dxf(true);
        &dxf[..]
    } else {
        bytes
    };
    let imp = crate::dxf::read_dxf_with(b, true)?;
    if imp.entities.is_empty() && imp.xrefs.is_empty() {
        return Err("el dibujo no tiene objetos en el espacio modelo".into());
    }
    Ok(XrefData {
        nested: imp.xrefs.iter().map(|x| x.name.clone()).collect(),
        entities: imp.entities.into_iter().zip(imp.entity_layers).zip(imp.entity_z).filter(|((g, _), _)| g.is_finite()).map(|((geom, (layer, color)), (z, thick))| Entity { id: 0, layer, color, geom, z, thick }).collect(),
        layers: imp.layers,
    })
}

fn block_err(name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        Some("Escriba un nombre para el bloque".into())
    } else if n.chars().count() > 200 || n.chars().any(|c| "<>/\\\":;?*|=`,".contains(c) || c.is_control()) {
        Some(format!("«{n}» no sirve como nombre: no puede llevar < > / \\ \" : ; ? * | = ` ,"))
    } else {
        None
    }
}

impl Project {
    pub fn block(&self, name: &str) -> Option<&Arc<BlockDef>> {
        self.blocks.iter().find(|b| b.name.eq_ignore_ascii_case(name))
    }

    /// Vuelve a unir cada inserción con su definición (tras abrir un archivo o cambiar un bloque).
    pub fn relink_blocks(&mut self) {
        let src: HashMap<String, Arc<BlockDef>> = self.blocks.iter().map(|b| (b.name.to_lowercase(), b.clone())).collect();
        let mut done: HashMap<String, Arc<BlockDef>> = HashMap::new();
        fn build(key: &str, src: &HashMap<String, Arc<BlockDef>>, done: &mut HashMap<String, Arc<BlockDef>>, stack: &mut Vec<String>) -> Option<Arc<BlockDef>> {
            if let Some(d) = done.get(key) {
                return Some(d.clone());
            }
            let b = src.get(key)?;
            if stack.iter().any(|s| s == key) || stack.len() > 64 {
                return None;
            }
            stack.push(key.into());
            let ents = b.entities.iter().map(|e| {
                let mut e = e.clone();
                if let Geometry::Insert(i) = &mut e.geom {
                    i.def = build(&i.name.to_lowercase(), src, done, stack);
                }
                e
            }).collect();
            stack.pop();
            let d = Arc::new(BlockDef::new(&b.name, b.base, ents, b.attdefs.clone()));
            done.insert(key.into(), d.clone());
            Some(d)
        }
        for k in src.keys() {
            build(k, &src, &mut done, &mut vec![]);
        }
        for b in &mut self.blocks {
            if let Some(d) = done.get(&b.name.to_lowercase()) {
                *b = d.clone();
            }
        }
        let papers = self.layouts.iter().any(|l| l.paper_space.as_ref().is_some_and(|p| p.entities.iter().any(|e| matches!(e.geom, Geometry::Insert(_)))));
        let link = |e: &mut Entity| {
            if let Geometry::Insert(i) = &mut e.geom {
                i.def = done.get(&i.name.to_lowercase()).cloned();
            }
        };
        if self.entities.iter().any(|e| matches!(e.geom, Geometry::Insert(_))) {
            self.entities.iter_mut().for_each(link);
        }
        if papers {
            self.layouts.iter_mut().filter_map(|l| l.paper_space.as_mut()).flat_map(|p| &mut p.entities).for_each(link);
        }
    }

    /// Crea o redefine un bloque. Las inserciones existentes toman el contenido nuevo.
    pub fn define_block(&mut self, name: &str, base: P2, entities: Vec<Entity>, attdefs: Vec<AttDef>) -> Result<(), String> {
        let name = name.trim();
        if let Some(e) = block_err(name) {
            return Err(e);
        }
        if entities.is_empty() && attdefs.is_empty() {
            return Err("El bloque no tiene objetos".into());
        }
        let d = BlockDef::new(name, base, entities, attdefs);
        if d.uses(name) {
            return Err(format!("«{name}» no puede contenerse a sí mismo"));
        }
        let d = Arc::new(d);
        match self.blocks.iter_mut().find(|b| b.name.eq_ignore_ascii_case(name)) {
            Some(b) => *b = d,
            None => self.blocks.push(d),
        }
        self.relink_blocks();
        Ok(())
    }

    /// Convierte objetos del dibujo en un bloque y los reemplaza por una inserción.
    pub fn block_from(&mut self, name: &str, base: P2, ids: &[u64]) -> Result<u64, String> {
        if self.block(name).is_some() {
            return Err(format!("Ya existe el bloque «{}»", name.trim()));
        }
        let set: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let ents: Vec<Entity> = self.entities.iter().filter(|e| set.contains(&e.id)).cloned().collect();
        if ents.is_empty() {
            return Err("Seleccione los objetos del bloque".into());
        }
        self.define_block(name, base, ents, vec![])?;
        self.entities.retain(|e| !set.contains(&e.id));
        self.insert_block(name, base, 0.0, [1.0; 3], 0.0)
    }

    /// Inserta un bloque con los valores iniciales de sus atributos.
    pub fn insert_block(&mut self, name: &str, p: P2, z: f64, s: [f64; 3], rot: f64) -> Result<u64, String> {
        let Some(d) = self.block(name).cloned() else { return Err(format!("No existe el bloque «{name}»")) };
        if s.iter().any(|v| !v.is_finite() || v.abs() < 1e-9) || !p.x.is_finite() || !p.y.is_finite() || !rot.is_finite() {
            return Err("La escala del bloque no puede ser cero".into());
        }
        let mut i = Insert { name: d.name.clone(), p, sx: s[0], sy: s[1], sz: s[2], rot, attribs: vec![], def: Some(d.clone()) };
        let x = i.aff(z);
        i.attribs = d.attdefs.iter().map(|a| attrib_of(a, &x)).collect();
        let id = self.add_entity(Geometry::Insert(Box::new(i)));
        if let Some(e) = self.entities.last_mut() {
            e.z = z;
        }
        Ok(id)
    }

    /// Descompone una inserción en sus objetos (un nivel). Los atributos quedan como textos con su valor.
    pub fn explode_insert(&mut self, id: u64) -> Option<Vec<u64>> {
        let k = self.entities.iter().position(|e| e.id == id && matches!(e.geom, Geometry::Insert(_)))?;
        let parts = self.entities[k].instance();
        if parts.is_empty() {
            return None;
        }
        self.entities.remove(k);
        let mut ids = Vec::new();
        for mut e in parts {
            e.id = self.new_id();
            if e.color == Some(0) {
                e.color = None;
            }
            ids.push(e.id);
            self.entities.push(e);
        }
        Some(ids)
    }

    /// Quita definiciones sin usar; devuelve sus nombres.
    pub fn purge_blocks(&mut self) -> Vec<String> {
        let mut used: std::collections::HashSet<String> = Default::default();
        fn walk(e: &Entity, used: &mut std::collections::HashSet<String>) {
            if let Geometry::Insert(i) = &e.geom {
                if used.insert(i.name.to_lowercase()) {
                    i.def.iter().flat_map(|d| &d.entities).for_each(|e| walk(e, used));
                }
            }
        }
        self.entities.iter().chain(self.layouts.iter().filter_map(|l| l.paper_space.as_ref()).flat_map(|p| &p.entities)).for_each(|e| walk(e, &mut used));
        let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.blocks).into_iter().partition(|b| used.contains(&b.name.to_lowercase()));
        self.blocks = keep;
        gone.iter().map(|b| b.name.clone()).collect()
    }

    /// Cuántas veces está puesto cada bloque directamente en el dibujo.
    pub fn block_counts(&self) -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for e in &self.entities {
            if let Geometry::Insert(i) = &e.geom {
                *m.entry(i.name.to_lowercase()).or_insert(0) += 1;
            }
        }
        m
    }

    /// Asigna el contenido de una referencia y crea sus capas («nombre|capa») para poder apagarlas.
    pub fn set_xref_data(&mut self, id: u64, data: Arc<XrefData>) {
        let Some(x) = self.xrefs.iter_mut().find(|x| x.id == id) else { return };
        let name = x.name.clone();
        x.data = Some(data.clone());
        let known: std::collections::HashSet<String> = self.layers.iter().map(|l| l.name.clone()).collect();
        for l in &data.layers {
            let n = format!("{name}|{}", l.name);
            if !known.contains(&n) {
                self.layers.push(Layer { name: n, ..l.clone() });
            }
        }
    }

    pub fn add_xref(&mut self, name: &str, path: &str, place: Aff) -> u64 {
        let base: String = name.chars().map(|c| if "<>/\\\":;?*|=`,".contains(c) { '_' } else { c }).collect();
        let base = if base.trim().is_empty() { "Referencia".to_string() } else { base.trim().to_string() };
        let mut n = base.clone();
        let mut k = 2;
        while self.xrefs.iter().any(|x| x.name.eq_ignore_ascii_case(&n)) {
            n = format!("{base} ({k})");
            k += 1;
        }
        let id = self.new_id();
        self.xrefs.push(Xref { id, name: n, path: path.into(), visible: true, place, data: None });
        id
    }

    /// Quita la referencia y las capas que solo eran suyas.
    pub fn detach_xref(&mut self, id: u64) {
        if let Some(k) = self.xrefs.iter().position(|x| x.id == id) {
            let pre = format!("{}|", self.xrefs.remove(k).name);
            let ents = &self.entities;
            self.layers.retain(|l| !l.name.starts_with(&pre) || ents.iter().any(|e| e.layer == l.name));
        }
    }

    /// Une la referencia al dibujo: pasa a ser un bloque insertado en el mismo sitio.
    pub fn bind_xref(&mut self, id: u64) -> Result<u64, String> {
        let Some(x) = self.xrefs.iter().find(|x| x.id == id).cloned() else { return Err("No existe esa referencia".into()) };
        let Some(d) = &x.data else { return Err(format!("«{}» no está cargada", x.name)) };
        let mut name = x.name.clone();
        let mut k = 2;
        while self.block(&name).is_some() {
            name = format!("{} ({k})", x.name);
            k += 1;
        }
        // los bloques de la referencia no pueden pisar los del dibujo con el mismo nombre
        let ren = |s: &str| format!("{name}$0${s}");
        fn fix(e: &Entity, ren: &dyn Fn(&str) -> String, defs: &mut Vec<Arc<BlockDef>>) -> Entity {
            let mut e = e.clone();
            if e.layer != "0" {
                e.layer = ren(&e.layer);
            }
            if let Geometry::Insert(i) = &mut e.geom {
                i.name = ren(&i.name);
                if let Some(d) = &i.def {
                    if !defs.iter().any(|x| x.name == i.name) {
                        let ents = d.entities.iter().map(|e| fix(e, ren, defs)).collect();
                        defs.push(Arc::new(BlockDef::new(&i.name, d.base, ents, d.attdefs.clone())));
                    }
                }
            }
            e
        }
        let mut defs = Vec::new();
        let ents: Vec<Entity> = d.entities.iter().map(|e| fix(e, &ren, &mut defs)).collect();
        let layers: Vec<Layer> = d.layers.iter().filter(|l| l.name != "0").map(|l| Layer { name: ren(&l.name), ..l.clone() }).collect();
        for mut l in layers {
            // conserva lo que el usuario haya apagado
            if let Some(o) = self.layer(&format!("{}|{}", x.name, l.name.rsplit("$0$").next().unwrap_or(""))) {
                (l.on, l.frozen, l.color) = (o.on, o.frozen, o.color);
            }
            if self.layer(&l.name).is_none() {
                self.layers.push(l);
            }
        }
        self.blocks.extend(defs);
        self.define_block(&name, P2::default(), ents, vec![])?;
        let i = Insert { name: name.clone(), p: P2::default(), sx: 1.0, sy: 1.0, sz: 1.0, rot: 0.0, attribs: vec![], def: self.block(&name).cloned() };
        let e = Entity::new(0, "0", None, Geometry::Insert(Box::new(i))).affine(&x.place);
        let nid = self.new_id();
        self.entities.push(Entity { id: nid, ..e });
        self.detach_xref(id);
        Ok(nid)
    }

    /// Objetos de las referencias visibles, ya colocados y con la capa «nombre|capa».
    pub fn xref_entities(&self) -> impl Iterator<Item = Entity> + '_ {
        self.xrefs.iter().filter(|x| x.visible).flat_map(|x| {
            x.data.iter().flat_map(|d| &d.entities).map(move |e| {
                let mut e = e.affine(&x.place);
                e.layer = format!("{}|{}", x.name, e.layer);
                e
            })
        })
    }

    /// Color de una capa, o None si está apagada. Dentro de una referencia la capa va con su prefijo.
    pub fn layer_lookup(&self) -> impl Fn(&str) -> Option<u8> + '_ {
        let m: HashMap<&str, &Layer> = self.layers.iter().map(|l| (l.name.as_str(), l)).collect();
        move |n: &str| match m.get(n) {
            Some(l) => l.visible().then_some(l.color),
            None => Some(7),
        }
    }
}

/// Atributo nuevo a partir de su definición.
pub fn attrib_of(a: &AttDef, x: &Aff) -> Attrib {
    Attrib { tag: a.tag.clone(), text: a.default.clone(), p: x.p(a.p), h: a.h * x.c.hypot(x.d), rot: x.dir(a.rot) }
}
