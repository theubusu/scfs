mips-linux-gnu-gcc -EB -mabi=32 -march=mips2 -mhard-float -fPIC -shared -O2 -o libscfs_zlib.so scfs_zlib.c libz.a -Wl,--exclude-libs,ALL

cp libscfs_zlib.so ../bin
