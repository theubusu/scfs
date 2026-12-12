mips-linux-gnu-gcc -EB -mabi=32 -march=mips2 -mhard-float -fPIC -shared -O2 -fno-stack-protector -U_FORTIFY_SOURCE -o fake_emma.so fake_emma.c
cp fake_emma.so ../bin