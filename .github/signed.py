# Is this program for an Apple chip signed? If not, a Mac would refuse to start it.
import struct, sys
data = open(sys.argv[1], "rb").read()
magic, cpu, _, _, count = struct.unpack_from("<5I", data)
assert magic == 0xFEEDFACF, "this is not a program for a Mac"
at, commands = 32, []
for _ in range(count):
    command, size = struct.unpack_from("<2I", data, at)
    commands.append(command)
    at += size
if cpu == 0x0100000C and 0x1D not in commands:
    sys.exit("The program is not signed: an Apple chip would refuse to start it.")
print("ok: a program for", "an Apple chip, signed" if cpu == 0x0100000C else "an Intel chip")
