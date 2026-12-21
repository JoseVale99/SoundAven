"""Compare two monitor ports in memory. Run only after removing headphones."""
import array
import ctypes as ct
import math
import os
import random
import statistics
import subprocess as sp
import sys
import tempfile
import time

sink = sys.argv[1]
def check():
    if sp.check_output(['pactl','get-default-sink'],text=True).strip()!=sink:
        raise RuntimeError("Output changed")
    if 'values=on' not in sp.check_output(['amixer','-c','PCH','cget','iface=CARD,name=Headphone Jack'],text=True):
        raise RuntimeError('No physical jack')
    if 'Active Port: analog-output-headphones' not in sp.check_output(['pactl','list','sinks'],env={**os.environ,'LC_ALL':'C'},text=True):
        raise RuntimeError('Wrong port')
    if 'timbryx.output:output_FL' not in sp.check_output(['pw-link','-l'],text=True):
        raise RuntimeError('Engine disconnected')
if input("Headphones off and other audio paused? Type READY to play: ")!='READY':
    sys.exit(1)
with tempfile.TemporaryDirectory() as tmp:
    with sp.Popen(['target/release/timbryx','--service',sink],env={**os.environ,'XDG_CONFIG_HOME':tmp}) as app:
        try:
            time.sleep(1)
            assert app.poll() is None
            check()
            with sp.Popen(['target/tools/monitor','5'],stdout=sp.PIPE) as probe:
                try:
                    time.sleep(.55)
                    for source,dest in [('timbryx','in'),(sink,'out')]:
                        sp.run(['pw-link',source+':monitor_FL','tim_probe:'+dest],check=True)
                    time.sleep(.45)
                    rng=random.Random(786)
                    mark=[rng.choice([-.001,.001])*math.sin(math.pi*i/4096)**2 for i in range(4096)]
                    signal=array.array('f')
                    for _ in range(5):
                        for x in [0.]*7200+mark+[0.]*3104: signal.extend([x,x])
                    check()
                    sp.run(['pacat','-d','timbryx','--raw','--rate=48000','--channels=2','--format=float32le','--latency-msec=40'],input=signal.tobytes(),check=True,timeout=4)
                    data=array.array('f',probe.communicate(timeout=7)[0])
                    assert probe.returncode==0
                finally:
                    if probe.poll() is None: probe.kill()
        finally:
            if app.poll() is None: app.terminate()
a,b=data[::2],data[1::2]
start=next(i for i,v in enumerate(a) if abs(v)>.00005)
lib=ct.CDLL('target/tools/correlate.so')
lags=[]
for j in range(5):
    i=start+14400*j
    if i+11750>len(a): break
    q=(ct.c_double*8201)()
    lib.corr(ct.c_void_p(data.buffer_info()[0]),i,q)
    lag=list(q).index(max(q))
    print("marker",j+1,"frames",lag,"ms",lag/48,"correlation",max(q))
    if max(q)>.25:lags.append(lag/48)
if len(lags)<3: sys.exit('Insufficient correlation')
print("median",statistics.median(lags))
