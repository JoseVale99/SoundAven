import array, os, random, statistics, subprocess, sys, time
pid=int(sys.argv[1])
rng=random.Random(109)
block=array.array('f',[rng.uniform(-.003,.003) for _ in range(96000)])
block[48000]=block[48001]=.10
player=subprocess.Popen(['pacat','-d','timbryx','--raw','--rate=48000','--channels=2','--format=float32le','--latency-msec=40'],stdin=subprocess.PIPE)
def sample():
    with open(f'/proc/{pid}/stat') as f:
        fields=f.read().rsplit(')',1)[1].split()
    return time.monotonic(),sum(map(int,fields[11:13]))/os.sysconf('SC_CLK_TCK'),int(fields[21])*os.sysconf('SC_PAGE_SIZE')/2**20
player.stdin.write(block)
a=sample()
rss=[]
for _ in range(10):
    player.stdin.write(block)
    rss.append(sample()[2])
b=sample()
print(f"seconds={b[0]-a[0]:.3f} CPU_one_core={(b[1]-a[1])*100/(b[0]-a[0]):.3f}% RSS_MiB_avg={statistics.mean(rss):.2f} RSS_MiB_max_sample={max(rss):.2f}")
player.stdin.close()
assert player.wait()==0
