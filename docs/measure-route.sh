# Shared by the service and KWin tests. Requires an isolated Pulse server.
sink(){ pactl list short sinks | awk '$2=="timbryx"{print $1}'; }
original=$(sink)
test -n "$original"
measure(){
sleep .65
test "$(sink)" = "$original"
kill -0 "$service"
python3 - "$1" <<'PY'
import subprocess,sys,array,math,threading
args=['--raw','--rate=48000','--channels=2','--format=float32le']
rec=subprocess.Popen(['parec','-d',sys.argv[1]+'.monitor',*args],stdout=subprocess.PIPE)
signal=array.array('f',[.1*math.sin(math.tau*(i//2)/48) for i in range(48000)])
player=threading.Thread(target=lambda:subprocess.run(['pacat','-d','timbryx',*args],input=signal.tobytes(),check=True))
player.start()
samples=array.array('f',rec.stdout.read(48000*8))
rec.terminate()
player.join()
print(sys.argv[1],max(samples))
assert .19<max(samples)<.21
PY
}
