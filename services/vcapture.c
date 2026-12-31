/* Virtual capture alternative: same CLI and JSONL output as vcapture.py.
   Reads BGRA frames from ffmpeg x11grab, emits dirty rect per frame.
   Virtual Xvfb capture only. Not DXGI, not WGC, not GPU proof. */
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <time.h>
#include <unistd.h>
#include <sys/wait.h>

static long long now_ms(void){
    struct timespec ts; clock_gettime(CLOCK_MONOTONIC,&ts);
    return ts.tv_sec*1000LL+ts.tv_nsec/1000000;
}
/* returns 1 if rect found */
static int dirty_rect(const unsigned char *prev,const unsigned char *cur,int w,int h,int r[4]){
    if(!prev){r[0]=0;r[1]=0;r[2]=w;r[3]=h;return 1;}
    size_t stride=(size_t)w*4;
    if(memcmp(prev,cur,stride*h)==0) return 0;
    int top=-1,bottom=-1,left=w,right=0;
    for(int y=0;y<h;y++){
        const unsigned char *a=prev+y*stride;
        const unsigned char *b=cur+y*stride;
        /* skip equal 64-byte chunks, then refine to the pixel */
        size_t lo=0;
        while(lo+64<=stride && memcmp(a+lo,b+lo,64)==0) lo+=64;
        while(lo<stride && memcmp(a+lo,b+lo,4)==0) lo+=4;
        if(lo>=stride) continue;
        size_t hi=stride;
        while(hi>=lo+64 && memcmp(a+hi-64,b+hi-64,64)==0) hi-=64;
        while(hi>lo && memcmp(a+hi-4,b+hi-4,4)==0) hi-=4;
        int lpx=(int)(lo/4), rpx=(int)(hi/4)-1;
        if(top<0) top=y;
        bottom=y;
        if(lpx<left) left=lpx;
        if(rpx+1>right) right=rpx+1;
    }
    if(top<0) return 0;
    r[0]=left;r[1]=top;r[2]=right-left;r[3]=bottom-top+1;
    return 1;
}
int main(int argc,char**argv){
    const char *display=":99",*size="1024x600",*outpath="-";
    int frames=30,fps=10;
    for(int i=1;i<argc;i++){
        if(!strcmp(argv[i],"--display")&&i+1<argc) display=argv[++i];
        else if(!strcmp(argv[i],"--size")&&i+1<argc) size=argv[++i];
        else if(!strcmp(argv[i],"--frames")&&i+1<argc) frames=atoi(argv[++i]);
        else if(!strcmp(argv[i],"--fps")&&i+1<argc) fps=atoi(argv[++i]);
        else if(!strcmp(argv[i],"--out")&&i+1<argc) outpath=argv[++i];
        else {fprintf(stderr,"unknown arg: %s\n",argv[i]);return 2;}
    }
    int w=0,h=0;
    if(sscanf(size,"%dx%d",&w,&h)!=2||w<1||h<1){fprintf(stderr,"bad size\n");return 2;}
    if(frames<1||frames>600||fps<1||fps>30){fprintf(stderr,"frames 1..600, fps 1..30\n");return 2;}
    char fpsbuf[16]; snprintf(fpsbuf,sizeof fpsbuf,"%d",fps);
    char framesbuf[16]; snprintf(framesbuf,sizeof framesbuf,"%d",frames);
    int pipefd[2]; if(pipe(pipefd)) return 1;
    pid_t pid=fork();
    if(pid==0){
        dup2(pipefd[1],1); close(pipefd[0]); close(pipefd[1]);
        execlp("nice","nice","-n","19","ffmpeg","-hide_banner","-loglevel","error",
               "-f","x11grab","-framerate",fpsbuf,"-video_size",size,"-i",display,
               "-frames:v",framesbuf,"-pix_fmt","bgra","-f","rawvideo","-",(char*)0);
        _exit(127);
    }
    close(pipefd[1]);
    FILE *in=fdopen(pipefd[0],"rb");
    FILE *out=!strcmp(outpath,"-")?stdout:fopen(outpath,"w");
    if(!out) return 1;
    size_t frame_bytes=(size_t)w*h*4;
    unsigned char *prev=NULL,*cur=malloc(frame_bytes);
    if(!cur) return 1;
    int changed=0; long long start=now_ms();
    for(int i=0;i<frames;i++){
        if(fread(cur,1,frame_bytes,in)<frame_bytes){
            fprintf(stderr,"vcapture: short frame %d\n",i); return 1;
        }
        int r[4]; int has=dirty_rect(prev,cur,w,h,r);
        if(has) changed++;
        fprintf(out,"{\"frame\": %d, \"present_time_ms\": %lld, \"item\": {\"width\": %d, \"height\": %d}, \"dirty_rects\": ",
                i,now_ms()-start,w,h);
        if(has) fprintf(out,"[[%d, %d, %d, %d]]",r[0],r[1],r[2],r[3]);
        else fprintf(out,"[]");
        fprintf(out,", \"accumulated_frames\": %d, \"source\": \"virtual-xvfb\"}\n",has?1:0);
        fflush(out);
        free(prev); prev=cur; cur=malloc(frame_bytes);
        if(!cur) return 1;
    }
    fclose(in); int st; waitpid(pid,&st,0);
    if(out!=stdout) fclose(out);
    fprintf(stderr,"vcapture %d frames, %d changed, %dx%d virtual, not DXGI or WGC\n",frames,changed,w,h);
    return 0;
}
