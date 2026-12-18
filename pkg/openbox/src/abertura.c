/* Som de abertura: ao subir o desktop, um processo filho toca /home/live/abertura.raw (s16le estereo 48 kHz) em /dev/dsp e sai.
   Sem arquivo, sem audio ou /dev/dsp ocupado (ex.: GBA aberto) -> silencio. Apagar o arquivo desliga o som. */
static int abpid;
static void abertura(void){ abpid=(int)S0(2); if(abpid!=0)return;   /* pai segue; filho toca */
  long f=S2(5,"/home/live/abertura.raw",0); if(f<0)S1(1,0);
  long d=S3(5,"/dev/dsp",1,0); if(d<0)S1(1,0);
  static u8 b[8192]; long n;
  while((n=S3(3,f,b,sizeof b))>0){ for(long o=0;o<n;){ long k=S3(4,d,b+o,n-o); if(k<0)goto fim; o+=k; if(o<n){ long ts[2]={0,10000000}; S2(162,ts,0); } } }
  for(int i=0;i<20;i++){ long ts[2]={0,50000000}; S2(162,ts,0); }   /* deixa o anel esvaziar antes de fechar (close pausa o stream) */
fim: S1(6,d); S1(1,0); }
static void abertura_reap(void){ if(abpid>0){ int st; if(S3(114,abpid,&st,1)!=0)abpid=0; } }   /* WNOHANG: colhe o filho quando terminar */
