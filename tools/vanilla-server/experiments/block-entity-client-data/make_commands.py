import sys
blocks = [l.strip() for l in open(sys.argv[1]) if l.strip()]
out = []
a = out.append
a("op Recorder")
a("gamemode creative Recorder")
a("forceload add 384 384 479 415")
a("WAIT 4")
a("fill 396 99 396 479 99 404 minecraft:stone")
a("fill 396 100 396 479 104 404 minecraft:air")
for i, b in enumerate(blocks):
    a(f"setblock {400 + 2 * i} 100 400 minecraft:{b}")
a("WAIT 2")
for i, _ in enumerate(blocks):
    a(f"data get block {400 + 2 * i} 100 400")
a("fill -24 99 -8 48 99 8 minecraft:stone")
a("fill -24 100 -8 48 104 8 minecraft:air")
a("tp Recorder 0.5 100 0.5 0 24")
a('setblock 0 100 3 minecraft:command_block{Command:"say hi",TrackOutput:1b,CustomName:"Cb",LastOutput:"out",LastExecution:5L}')
a("WAIT 1")
for i, b in enumerate(blocks):
    a(f"setblock {-24 + 2 * i} 100 -6 minecraft:{b}")
a("WAIT 18")
a("tp Recorder 401 100 395 0 24")
a("WAIT 8")
print("\n".join(out))
