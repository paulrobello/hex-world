"""Writes the desert's two shot scripts (P6): desert.json, the review views, and shrub-motion.json, runs of
consecutive frames that shrub_motion.py measures. Prop positions are the layout's at world seed 1, so
a change to the desert's scatter rules moves them. From the repo root:
python3 docs/checkpoints/desert/make_shots.py"""
import json
def w(q,r): return 27.7128*(q+r/2), 24.0*r
c=[]; sel=[None]
def put(id,*cells):
    for q,r in cells:
        if sel[0]!=id: c.append({"cmd":"select_tile","id":id}); sel[0]=id
        c.append({"cmd":"place","q":q,"r":r})
def cam(pos,at,name,wait=40):
    c.append({"cmd":"camera","pos":[round(v,2) for v in pos],"look_at":[round(v,2) for v in at]})
    c.append({"cmd":"wait","frames":wait}); c.append({"cmd":"screenshot","name":name})
put("meadow",(1,0),(2,0),(-1,0))
put("meadow",(-1,-1),(0,-1),(-1,1),(0,1))
put("desert",(-2,0))                       # one tile alone in meadow
put("meadow",(-2,-1),(-3,0),(-3,1),(-2,1))
put("desert",(3,0),(4,0),(5,0),(4,-1),(5,-1),(3,1),(4,1),(5,1),(6,-1))   # the group, turned by cell
put("forest",(2,1),(2,2),(1,2))
put("meadow",(1,1),(2,-1),(3,-1),(4,-2),(5,-2),(6,-2))
put("desert",(3,2),(4,2),(5,2))
put("road_straight",(3,3),(4,3),(2,3),(5,3))
put("desert",(2,4),(3,4),(4,4))
c.append({"cmd":"unpin"}); c.append({"cmd":"set_tool","mode":"bulldoze"}); c.append({"cmd":"hover","q":16,"r":-14})
c.append({"cmd":"wait","frames":420}); BUILT=len(c)
x,z=w(-2,0); cam((x+4,34,z+36),(x,0,z+1),"desert-one",60)
gx,gz=w(4,0); cam((gx+10,78,gz+86),(gx+6,0,gz+10),"desert-group",60)
cam((gx+8,118,gz+34),(gx+8,0,gz+14),"desert-group-top",60)
# the seam between (4,0) and (5,0), and the corner of (4,0),(5,0),(4,1)
sx=(w(4,0)[0]+w(5,0)[0])/2; cam((sx+3,7,13),(sx,0,1),"desert-seam-close",60)
cam((sx+8,2.4,20),(sx-6,0.3,-4),"desert-seam-low",40)
mx,mz=w(3,0); cam((mx-20,8,mz+13),(mx-12,0,mz-1),"desert-meadow-seam",60)
fx=(w(2,1)[0]+w(3,1)[0])/2; cam((fx+9,8,w(3,1)[1]+13),(fx,0,w(3,1)[1]-1),"desert-forest-seam",60)
rx,rz=w(3,3); cam((rx+30,40,rz+46),(rx+16,0,rz-2),"desert-road",60)
c.append({"cmd":"dump_state","name":"desert-state"})
# The props on the real sand: play distance, dune flanks, the large sandstone close up.
def props(name): cam((147,22,34),(139.5,0,-1),name,60)
props("desert-props-play")
cam((-52.6,2.7,7.2),(-58.6,0.9,1.2),"desert-props-slope",60)
cam((117.4,3.0,58.6),(111.4,1.9,51.2),"desert-props-slope-cactus",60)
cam((177.8,2.0,49.0),(173.9,0.6,44.4),"desert-sandstone-close",60)
cam((169.6,1.5,40.0),(173.9,0.6,44.4),"desert-sandstone-close-back",60)
c.append({"cmd":"set_season","season":"autumn"}); c.append({"cmd":"wait","frames":420}); props("desert-props-autumn")
c.append({"cmd":"set_season","season":"winter"}); c.append({"cmd":"wait","frames":420})
cam((gx+10,78,gz+86),(gx+6,0,gz+10),"desert-winter",60); props("desert-props-winter")
c.append({"cmd":"set_season","season":"summer"}); c.append({"cmd":"wait","frames":420})
c.append({"cmd":"set_weather","wetness":1.0}); cam((gx+10,78,gz+86),(gx+6,0,gz+10),"desert-wet",60)
c.append({"cmd":"set_weather","wetness":0.0})
c.append({"cmd":"set_time_of_day","hour":22}); cam((gx+10,78,gz+86),(gx+6,0,gz+10),"desert-night",120)
c.append({"cmd":"set_time_of_day","hour":12}); c.append({"cmd":"wait","frames":60})
c.append({"cmd":"debug","force_lod":"2"}); cam((gx+30,150,gz+230),(gx+6,0,gz+10),"desert-lod2-far",60)
c.append({"cmd":"debug","force_lod":"auto"})
c.append({"cmd":"walk","on":True,"pointer_lock":None}); c.append({"cmd":"wait","frames":30})
ex,ez=w(4,1)
for name,px,pz,h,p in (("desert-eye",ex-9,ez+3,60,-6),("desert-eye-rim",w(3,0)[0]-15,2,95,-8),("desert-props-eye",151,10,322,-4)):
    c.append({"cmd":"walk_to","x":round(px,2),"z":round(pz,2),"heading":h,"pitch":p}); c.append({"cmd":"wait","frames":90}); c.append({"cmd":"screenshot","name":name})
c.append({"cmd":"wait","frames":30}); c.append({"cmd":"exit"})
def write(name):
    open(f"docs/checkpoints/desert/{name}.json","w").write("[\n"+",\n".join("  "+json.dumps(x) for x in c)+"\n]\n")
write("desert")
# Consecutive frames of a shrub, a barrel cactus and a small sandstone in one view: camera held (wind
# only) and drifting 5 cm a frame, near and far.
c=c[:BUILT]
AT=(139.0,0.4,23.5)
for dist in (60,110):
    for mode in ("held","drift"):
        for k in range(16):
            x=AT[0]+(0.05*k if mode=="drift" else 0.0)
            c.append({"cmd":"camera","pos":[round(x+0.05*dist,3),round(0.65*dist,3),round(AT[2]+0.76*dist,3)],"look_at":[round(x,3),AT[1],AT[2]]})
            c.append({"cmd":"wait","frames":60 if k==0 else 1}); c.append({"cmd":"screenshot","name":f"shrub-{mode}-{dist}-{k:02d}"})
c.append({"cmd":"wait","frames":30}); c.append({"cmd":"exit"})
write("shrub-motion")
