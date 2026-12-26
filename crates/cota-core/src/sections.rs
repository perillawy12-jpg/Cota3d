//! Líneas de muestreo, secciones transversales, áreas y volúmenes por área media.
use crate::alignment::Alignment;
use crate::corridor::Corridor;
use crate::geom::{area_between, station_text};
use crate::surface::Tin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SampleLineGroup {
    pub id: u64,
    pub name: String,
    pub alignment_id: u64,
    pub ground_surface_id: Option<u64>,
    pub corridor_id: Option<u64>,
    pub left_width: f64,
    pub right_width: f64,
    pub interval: f64,
    /// Factor de expansión para el relleno (compactación) y de abundamiento del corte.
    pub fill_factor: f64,
    pub cut_factor: f64,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub station: f64,
    pub ground: Vec<(f64, f64)>,
    /// Tramos (desplazamientos) sin superficie de terreno: no se dibujan ni cubican.
    #[serde(default)]
    pub gaps: Vec<(f64, f64)>,
    pub design: Vec<(f64, f64)>,
    pub cut_area: f64,
    pub fill_area: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VolumeRow {
    pub station: f64,
    pub cut_area: f64,
    pub fill_area: f64,
    pub cut_vol: f64,
    pub fill_vol: f64,
    pub cum_cut: f64,
    pub cum_fill: f64,
    /// Ordenada de la curva de masas (corte ajustado - relleno ajustado, acumulado).
    pub mass: f64,
}

impl SampleLineGroup {
    pub fn rebuild(&mut self, al: &Alignment, ground: Option<&Tin>, corridor: Option<&Corridor>) {
        let mut stations: Vec<f64> = Vec::new();
        if let Some(c) = corridor {
            stations = c.sections.iter().map(|s| s.station).collect();
            // conservar solo las abscisas en el intervalo pedido + singulares
            let iv = self.interval.max(1.0);
            stations.retain(|s| {
                let r = (s / iv).round() * iv;
                (s - r).abs() < 0.01 || c.sections.first().map(|f| f.station == *s).unwrap_or(false) || c.sections.last().map(|f| f.station == *s).unwrap_or(false)
            });
        }
        if stations.is_empty() {
            let mut s = al.start_station;
            let e = al.end_station();
            let step = self.interval.max(1.0).max((e - s) / 20_000.0);
            while s < e {
                stations.push(s);
                s += step;
            }
            stations.push(e);
        }
        self.sections.clear();
        for st in stations {
            // corte exacto por la TIN: un punto en cada arista cruzada, así ningún quiebre se pierde
            let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
            if let (Some(t), Some((a, _)), Some((b, _))) = (ground, al.point_at(st, -self.left_width), al.point_at(st, self.right_width)) {
                runs = t.cut(a, b);
                runs.iter_mut().flatten().for_each(|p| p.0 -= self.left_width);
            }
            let design: Vec<(f64, f64)> = corridor
                .and_then(|c| c.sections.iter().find(|s| (s.station - st).abs() < 0.01))
                .map(|s| s.pts.iter().map(|p| (p.off, p.z)).collect())
                .unwrap_or_default();
            let mut d = design.clone();
            d.sort_by(|a, b| a.0.total_cmp(&b.0));
            // relleno = diseño sobre terreno; corte = terreno sobre diseño
            let (mut fill, mut cut) = (0.0, 0.0);
            for r in &runs {
                let (f, c) = area_between(&d, r);
                fill += f;
                cut += c;
            }
            let gaps = runs.windows(2).map(|w| (w[0][w[0].len() - 1].0, w[1][0].0)).collect();
            let g: Vec<(f64, f64)> = runs.into_iter().flatten().collect();
            self.sections.push(Section { station: st, ground: g, gaps, design: d, cut_area: cut, fill_area: fill });
        }
    }

    pub fn volumes(&self) -> Vec<VolumeRow> {
        let mut rows = Vec::new();
        let (mut cc, mut cf, mut mass) = (0.0, 0.0, 0.0);
        for (i, s) in self.sections.iter().enumerate() {
            let (vc, vf) = if i == 0 {
                (0.0, 0.0)
            } else {
                let p = &self.sections[i - 1];
                let l = s.station - p.station;
                ((p.cut_area + s.cut_area) * 0.5 * l, (p.fill_area + s.fill_area) * 0.5 * l)
            };
            cc += vc;
            cf += vf;
            mass += vc * self.cut_factor - vf * self.fill_factor;
            rows.push(VolumeRow { station: s.station, cut_area: s.cut_area, fill_area: s.fill_area, cut_vol: vc, fill_vol: vf, cum_cut: cc, cum_fill: cf, mass });
        }
        rows
    }

    pub fn volume_report(&self) -> String {
        let mut s = String::from("Abscisa,Area corte m2,Area relleno m2,Vol corte m3,Vol relleno m3,Corte acum m3,Relleno acum m3,Masa m3\n");
        for r in self.volumes() {
            s += &format!(
                "{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}\n",
                station_text(r.station),
                r.cut_area,
                r.fill_area,
                r.cut_vol,
                r.fill_vol,
                r.cum_cut,
                r.cum_fill,
                r.mass
            );
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_end_area() {
        let mk = |st: f64, c: f64, f: f64| Section { station: st, ground: vec![], gaps: vec![], design: vec![], cut_area: c, fill_area: f };
        let g = SampleLineGroup {
            id: 1,
            name: "S".into(),
            alignment_id: 1,
            ground_surface_id: None,
            corridor_id: None,
            left_width: 20.0,
            right_width: 20.0,
            interval: 20.0,
            fill_factor: 1.0,
            cut_factor: 1.0,
            sections: vec![mk(0.0, 10.0, 0.0), mk(20.0, 20.0, 4.0)],
        };
        let v = g.volumes();
        assert!((v[1].cut_vol - 300.0).abs() < 1e-9 && (v[1].fill_vol - 40.0).abs() < 1e-9);
        assert!((v[1].mass - 260.0).abs() < 1e-9);
    }
}
