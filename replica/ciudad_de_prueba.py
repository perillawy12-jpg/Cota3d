# Mapa de ciudad de prueba hecho con ezdxf (ajeno a Cota 3D): cada tipo de objeto con su altura conocida
import ezdxf, random, math
from ezdxf.render import forms
from ezdxf.acis import api as acis
from ezdxf.enums import TextEntityAlignment
random.seed(1)
O=(4880000.0,2070000.0,2550.0)
def P(x,y,z=0): return (O[0]+x,O[1]+y,O[2]+z)
for ver in ("R2010","R2018"):
    d=ezdxf.new(ver,setup=True); m=d.modelspace()
    for n,c in [("CURVAS",32),("PREDIOS",8),("VIAS",7),("EDIF_THICK",30),("EDIF_FACE",40),("EDIF_POLYFACE",50),("EDIF_MESH",60),("EDIF_SOLID",70),("ARBOLES",3),("NOMBRES",2),("TERRENO_MALLA",94),("IMAGEN",7),("LINEA_ALTA",1)]: d.layers.add(n,color=c)
    for k in range(6): m.add_lwpolyline([(O[0]+x,O[1]+40*k+10*math.sin(x/50)) for x in range(0,401,20)],dxfattribs={"layer":"CURVAS","elevation":O[2]+2*k})
    m.add_polyline3d([P(0,0,1),P(100,50,4),P(200,80,9)],dxfattribs={"layer":"VIAS"})
    for i in range(5):
        m.add_lwpolyline([(O[0]+20+40*i,O[1]+20),(O[0]+45+40*i,O[1]+20),(O[0]+45+40*i,O[1]+40),(O[0]+20+40*i,O[1]+40)],close=True,dxfattribs={"layer":"PREDIOS"})
    m.add_lwpolyline([(O[0]+20,O[1]+60),(O[0]+30,O[1]+60),(O[0]+30,O[1]+75),(O[0]+20,O[1]+75)],close=True,dxfattribs={"layer":"EDIF_THICK","elevation":O[2],"thickness":12})
    m.add_line(P(40,60),P(50,60),dxfattribs={"layer":"EDIF_THICK","thickness":7})
    m.add_circle(P(60,65),4,dxfattribs={"layer":"EDIF_THICK","thickness":15})
    cube=forms.cube(center=False)
    c=cube.copy(); c.scale(10,8,20); c.translate(*P(80,60)); c.render_3dfaces(m,dxfattribs={"layer":"EDIF_FACE"})
    c=cube.copy(); c.scale(10,8,25); c.translate(*P(100,60)); c.render_polyface(m,dxfattribs={"layer":"EDIF_POLYFACE"})
    c=cube.copy(); c.scale(10,8,30); c.translate(*P(120,60)); c.render_mesh(m,dxfattribs={"layer":"EDIF_MESH"})
    from ezdxf.render import MeshTransformer
    for (x,pts) in ((140,[(0,0),(10,0),(10,8),(0,8)]),(160,[(0,0),(12,0),(12,4),(5,4),(5,9),(0,9)])):
        s=forms.extrude([(a,b,0) for a,b in pts],[(0,0,0),(0,0,35)],close=True,caps=True); s=MeshTransformer.from_builder(s); 
        s.translate(*P(x,60)); body=acis.body_from_mesh(s)
        e=m.add_3dsolid(dxfattribs={"layer":"EDIF_SOLID"}); acis.export_dxf(e,[body])
    b=d.blocks.new("ARBOL"); b.add_circle((0,0),1.5); b.add_line((0,0,0),(0,0,5)); b.add_attdef("ESPECIE",(2,0),dxfattribs={"height":1})
    for i in range(8):
        r=m.add_blockref("ARBOL",P(10+25*i,100,1),dxfattribs={"layer":"ARBOLES","xscale":1+i*.1,"yscale":1+i*.1,"zscale":1+i*.1,"rotation":10*i}); r.add_auto_attribs({"ESPECIE":"Ocobo %d"%i})
    m.add_text("CALLE 10",dxfattribs={"layer":"NOMBRES","height":3,"insert":P(150,110,3)})
    q=m.add_polymesh((5,4),dxfattribs={"layer":"TERRENO_MALLA"})
    for i in range(5):
        for j in range(4): q.set_mesh_vertex((i,j),P(220+i*10,60+j*10,i+j))
    im=d.add_image_def("orto.png",size_in_pixel=(64,32)); m.add_image(im,P(300,60),(64,32),rotation=0,dxfattribs={"layer":"IMAGEN"})
    x=d.add_xref_def("barrio_sur.dwg","barrio_sur"); m.add_blockref("barrio_sur",P(0,0))
    d.saveas(f"/tmp/ciudad_{ver}.dxf")
