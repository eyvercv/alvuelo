"""Alvuelo, 120 bpm. Render the original 20-second stereo score and cues."""
import wave
import numpy as np
from scipy.signal import butter, sosfilt
from pathlib import Path
import sys

folder = Path(sys.argv[1])
rate = 48000
rng = np.random.default_rng(112)
song = np.zeros((rate * 20, 2))
tau = np.pi * 2

def put(at, signal, pan=0):
    idx = int(at * rate)
    m = min(len(signal), len(song) - idx)
    if m > 0:
        song[idx:idx+m] += signal[:m, None] * np.sqrt([1-pan, 1+pan])

def tone(at, key, duration, volume, pan=0, pad=False):
    t = np.arange(int(rate * duration)) / rate
    phase = tau * 440 * 2**((key-69)/12) * t
    env = np.minimum(1, t / (.15 if pad else .006)) * np.exp(-(1.7 if pad else 4.9)*t/duration)
    env *= np.minimum(1, (duration-t)/.14)
    note = (np.sin(phase + .52*np.sin(2*phase)*np.exp(-11*t)) + .28*np.sin(phase*1.002) + .14*np.sin(2.001*phase))
    put(at, note*env*volume, pan)

def air(at, duration, amp, lo, hi, sweep=False):
    t = np.arange(int(rate*duration))/rate
    env = np.sin(np.pi*t/duration)**3 if sweep else np.exp(-50*t)
    samples = sosfilt(butter(2, [lo,hi], fs=rate, btype='band', output='sos'),rng.normal(size=t.shape))
    put(at, samples*amp*env, -.48)
    put(at+.009, samples*amp*env, .6)

for i,chord in enumerate([(38,57,61,64,66),(42,57,61,64,68),(35,54,57,61,66),
                          (31,54,57,59,62),(33,52,57,59,64),(38,57,61,64,66),
                          (42,56,57,61,64),(35,54,57,61,66),(31,54,57,59,62),(38,57,61,64,66)]):
    start=2*i
    for j,n in enumerate(chord):
        tone(start+j*.031,n,2.7,.062 if j else .127,(-.55,.55)[j%2],True)
    for j,k in enumerate([1,3,2,4,3]):
        at=start+[0,.375,.75,1.25,1.625][j]
        if at>18.1 or (i in [2,3,4] and j%2): continue
        tone(at,chord[k]+12,1.09,.111 if j==0 else .074,.4*np.sin(j))
        tone(at+.375,chord[k]+12,1.13,.026,-.42*np.sin(j))
for b in range(6,36):
    at=.5*b
    if b%2==0 or b in (15,19,29):
        t=np.arange(int(.34*rate))/rate
        put(at,.36*np.sin(tau*(49*t+1.92*(1-np.exp(-43*t))))*np.exp(-14*t)*np.minimum(1,500*t))
    else:
        air(at,.124,.11,1400,7800)
        tone(at,57,.13,.086)
    air(at+.25,.082,.04,6700,12200)
for at in [0.53,2.93,8.36,9.96,11.52,12.95,14.97,15.52]:
    air(at-.43,.63,.056,350,4800,True)
for i,at in enumerate([.68,.84,1,1.16,3.48,4.04,4.45,4.96,5.61,6.09,6.61,7.07]):
    air(at,.09,.056,2800,7000)
    tone(at,[81,85,88,90][i%4],.18,.037)
for at,key in [(8.18,76),(8.31,81),(15.12,69),(15.37,78),(15.62,81),(16.12,85),(17,88),(18,90)]:
    tone(at,key,1.5,.116)
song *= np.minimum(1,np.arange(len(song))[::-1]/(rate*1.03))[:,None]
assert np.isfinite(song).all() and np.max(abs(song))>0
with wave.open(str(folder/'tema.wav'),'wb') as f:
    f.setparams((2,2,rate,0,'NONE',''))
    f.writeframes((np.tanh(song)*31500).astype('<i2').tobytes())
