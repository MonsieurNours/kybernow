"""Écrit le script `hid` d'une manette (X, Y, Z, RZ sur 8 bits, 16 boutons) : stick à `hz`, bouton A toutes les 200 ms."""
import json,sys,math
hz=int(sys.argv[1]); secs=float(sys.argv[2])
d=[0x05,0x01,0x09,0x05,0xa1,0x01, 0x05,0x09,0x19,0x01,0x29,0x10,0x15,0x00,0x25,0x01,0x75,0x01,0x95,0x10,0x81,0x02,
   0x05,0x01,0x15,0x00,0x26,0xff,0x00,0x75,0x08,0x95,0x04,0x09,0x30,0x09,0x31,0x09,0x32,0x09,0x35,0x81,0x02, 0xc0]
P=print
P(json.dumps({"id":1,"command":"register","name":"Manette d'essai","vid":0x045e,"pid":0x02fd,"bus":"bluetooth","descriptor":d}))
P(json.dumps({"id":1,"command":"delay","duration":2500}))
step=1000//hz; n=int(secs*1000/step)
for i in range(n):
    a=i*step/1000*2*math.pi*0.7; t=i*step
    b=1 if (t//100)%2 else 0
    P(json.dumps({"id":1,"command":"report","report":[b,0,int(128+120*math.cos(a)),int(128+120*math.sin(a)),128,128]}))
    P(json.dumps({"id":1,"command":"delay","duration":step}))
