import struct
import sys
import os

with open(sys.argv[1], "rb") as file:
    filesize = os.path.getsize(sys.argv[1])
    file.seek(0x17)
    meta_blksize_shift = struct.unpack(">B", file.read(1))[0]
    meta_blksize =  1<<meta_blksize_shift
    print(f"[sb] meta blocksize = {meta_blksize}")
    
    file.seek(0xb4)
    data_start = struct.unpack(">I", file.read(4))[0]
    print(f"[sb] data start = {data_start}")
    
    file.seek(data_start)
    #find start of compresseddata
    while True:
        file.read(meta_blksize)
        ptr = struct.unpack(">I", file.read(4))[0]
        file.seek(file.tell()-4)
        if ptr < filesize: 
            break
            
    print(f"compdata start = {file.tell()}")
    
    fid = 0
    
    #do
    #for i in range(10):
    while True:
        #for file
        print(f"[File #{fid}] ({file.tell()})")
        fptr = []
        while True:
            ptr = struct.unpack(">I", file.read(4))[0]
            if len(fptr) > 1:
                if ptr < fptr[0]:
                    break
            
            if ptr > filesize: 
                break
                
            if ptr == 0:
                print("END?")
                exit()
                
            fptr.append(ptr)
            #print(f"    {ptr}")
        
        #visit pointers
        for p in fptr[:-1]:
            file.seek(p)
            dsize = struct.unpack(">I", file.read(4))[0]
            leaked = file.read(12)
            print(f"    [@{p}] size={dsize}, leaked={leaked}")
        
        #the last ptr is start for next file
        file.seek(fptr[-1])
        fid += 1