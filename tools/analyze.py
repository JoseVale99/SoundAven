import array,statistics,sys
data=array.array('f',open(sys.argv[1],'rb').read())
lags=[]
for ch in [0,1]:
    indices=[]
    for i,x in enumerate(data[ch::2]):
        if x>.02 and (not indices or i-indices[-1]>24000):
            indices.append(i)
    print("marker frames",indices)
    lags.append(indices)
assert len(lags[0])==len(lags[1])==11
ms=[(b-a)/48 for a,b in zip(*lags)]
print("latency_ms",ms,"median",statistics.median(ms),"mean",statistics.mean(ms))
