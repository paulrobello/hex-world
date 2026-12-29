"""Writes river.json, coast.json and pool.json here: the water stones from a walker's eye, on the places the play
scatter gives them with `--seed 1` (`layout` of each cell; run with --scenario play --tier high --tilt off)."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
C=lambda q,r:(27.7128*(q+r/2),24.0*r)
s=[]
def cmd(c,**k): s.append({"cmd":c,**k})
def world(tiles):
    cmd("new_world"); cmd("wait",frames=20)
    for t,q,r in tiles: cmd("select_tile",id=t); cmd("place",q=q,r=r)
    cmd("toggle",what="photo"); cmd("photo",dof="off",fov=60,pause_agents=False); cmd("hover",q=16,r=-14)
    cmd("set_time_of_day",hour=13.0,auto=False); cmd("wait",frames=420)
def shot(name,cell,at,away,dist,eye=None,up=0.1):
    """From `dist` m away in direction `away` (degrees, 0 = +x, 90 = +z), eye 1.7 m over the bank or `eye`."""
    x,z=C(*cell); x+=at[0]; z+=at[2]; a=math.radians(away)
    cmd("camera",pos=[round(x+dist*math.cos(a),3),eye if eye is not None else round(at[1]+1.7,3),round(z+dist*math.sin(a),3)],look_at=[round(x,3),round(at[1]+up,3),round(z,3)])
    cmd("wait",frames=45); cmd("screenshot",name="st-"+name); cmd("wait",frames=2)
def done(): cmd("toggle",what="photo"); cmd("wait",frames=5)
world([("meadow",0,1),("river_straight",0,2),("river_straight",-1,2),("river_spring",1,1),("meadow",0,3),("meadow",-1,3)])
a=(-1,2); S=(0.142,-1.292,4.116); B=(-8.799,-1.018,4.404)
for n,d in (("sun-behind",20),("sun-side",110),("sun-ahead",200)): shot("river-"+n,a,S,d,2.6)
shot("river-near",a,S,75,1.5); shot("river-b",a,B,70,2.6); shot("river-b-uphill",a,B,250,2.6,eye=0.2)
shot("river-c",(0,2),(-11.916,-1.001,-4.435),290,2.8); shot("river-play",a,S,60,60,eye=52)
G=(-2+5.65*math.cos(math.radians(128)),-1.35,5.65*math.sin(math.radians(128)))
shot("spring-near",(1,1),G,20,2.6,eye=0.3); shot("spring-side",(1,1),G,200,2.6,eye=1.2); shot("spring-pool",(1,1),(-2,-1.4,0),40,12,eye=1.7)
shot("spring-play",(1,1),(-2,-1.4,0),60,50,eye=45); shot("river-c-spring",(1,1),(4.901,-1.483,3.920),60,2.6)
done()
json.dump(s,open(HERE / 'river.json','w'))
s.clear()
world([("meadow",-1,1),("meadow",-1,0),("beach",0,1),("beach",-1,2),("meadow",-2,2),("beach",-2,3),("ocean",0,2),("ocean",-1,3),("ocean",1,1),("crater_pool",0,-1)])
D=(-2,3); P=(-8.348,-0.032,0.260); R=(-1.611,-0.097,-9.562)
for n,d in (("sun-behind",20),("sun-side",110),("sun-ahead",200)): shot("beach-"+n,D,P,d,1.6)
shot("beach-c",D,R,60,1.6); shot("beach-c-far",D,R,60,4); shot("beach-b",(0,1),(0.079,-0.065,-13.340),60,1.6); shot("beach-play",D,P,60,45,eye=38)
O=(0,2)
shot("seabed-rock",O,(-0.004,-4,-1.731),60,1.6,eye=-2.6); shot("seabed-pebbles",O,(-3.171,-4,0.687),60,1.4,eye=-2.8)
shot("seabed-above",O,(1.0,-4,2.5),60,3.5,eye=0.8); shot("seabed-play",O,(1.0,-4,2.5),60,40,eye=40)
done()
json.dump(s+[{"cmd":"exit"}],open(HERE / 'coast.json','w'))
r=json.load(open(HERE / 'river.json')); json.dump(r+[{"cmd":"dump_state","name":"st-state"},{"cmd":"exit"}],open(HERE / 'river.json','w'))
s.clear()
world([("crater_pool",1,0),("meadow",0,1),("meadow",1,-1)])
for n,at,d in (("pool-a",(4.429,-2.911,-0.110),180),("pool-c",(3.970,-2.799,-2.966),150),("pool-b",(-1.386,-2.822,4.228),-70)): shot(n,(1,0),at,d,1.8)
done()
json.dump(s+[{"cmd":"exit"}],open(HERE / 'pool.json','w'))
