static void note_load(Note*N){ N->n=N->cur=N->top=N->dirty=N->cut=0; long fd=S2(5,N->path,0); if(fd<0)return; long r; while(N->n<NB-1&&(r=S3(3,fd,N->b+N->n,NB-1-N->n))>0)N->n+=r; { char c; if(N->n>=NB-1&&S3(3,fd,&c,1)>0)N->cut=1; } S1(6,fd); // maior que o buffer: so leitura (salvar apagava o resto)
  for(int i=0;i<N->n;i++)if(N->b[i]=='\r')N->b[i]=' '; }
static int note_save(Note*N){ if(N->cut)return -1; long fd=S3(5,N->path,0x241,0644); if(fd<0)return -1; int ok=S3(4,fd,N->b,N->n)==N->n; S1(6,fd); if(ok)N->dirty=0; return ok?0:-1; }
static void note_title(Win*w){ Note*N=&nt[w->ti]; scpy(w->title,bname(N->path),N->cut?11:22); if(N->cut)scat(w->title," (so ler)",24); if(N->dirty)scat(w->title,"*",24); }
static void nxy(Note*N,int cols,int idx,int*R,int*C){ int r=0,c=0; for(int i=0;i<idx;i++){ if(N->b[i]=='\n'){r++;c=0;} else { if(c>=cols){r++;c=0;} c++; } } if(c>=cols){r++;c=0;} *R=r;*C=c; }
static int nmove(Note*N,int cols,int tr,int tc){ int r=0,c=0,best=-1; for(int i=0;i<=N->n;i++){ int rr=r,cc=c; if(cc>=cols){rr++;cc=0;} if(rr==tr&&cc<=tc)best=i; if(rr>tr||i==N->n)break;
  if(N->b[i]=='\n'){r++;c=0;} else { if(c>=cols){r++;c=0;} c++; } } return best; }
static void note_ins(Note*N,int ch){ if(N->cut||N->n>=NB-1)return; memmove(N->b+N->cur+1,N->b+N->cur,N->n-N->cur); N->b[N->cur++]=ch; N->n++; N->dirty=1; }
static void note_del(Note*N,int at){ if(N->cut||at<0||at>=N->n)return; memmove(N->b+at,N->b+at+1,N->n-at-1); N->n--; N->dirty=1; if(N->cur>at)N->cur--; }
static void note_vis(Win*w){ Note*N=&nt[w->ti]; int R,C,rows=nrows(w); nxy(N,ncols(w),N->cur,&R,&C); if(R<N->top)N->top=R; if(R>=N->top+rows)N->top=R-rows+1; if(N->top<0)N->top=0; }
static void dnotes(Win*w,int cx,int cy,int cw,int ch){ Note*N=&nt[w->ti]; int f=(focus>=0&&w==&ws[focus]),cols=ncols(w),rows=nrows(w),R,C;
  fill(cx,cy,cw,24,0x2b313a); icon(cx+8,cy+4,IC_FILE); icon(cx+36,cy+4,IC_OPEN); icon(cx+64,cy+4,IC_SAVE);
  fill(cx,cy+24,cw,ch-42,light?0xf4f4f0:0x1b1f26); fill(cx,cy+23,cw,1,acc); nxy(N,cols,N->cur,&R,&C); int r=0,c=0;
  for(int i=0;i<N->n;i++){ char k=N->b[i]; if(k=='\n'){r++;c=0;continue;} if(c>=cols){r++;c=0;} if(r>=N->top+rows)break; if(r>=N->top)gch(cx+4+c*8,cy+26+(r-N->top)*16,(u8)k,light?0x202020:0xd8dde3,-1,1); c++; }
  if(f&&R>=N->top&&R<N->top+rows)fill(cx+4+C*8,cy+26+(R-N->top)*16,2,16,light?acc:((acc>>1)&0x7f7f7f)+0x7f7f7f);
  fill(cx,cy+ch-18,cw,18,0x262a31); char p[48]; scpy(p,N->path,(cw-150)/8<48?(cw-150)/8:48); text(cx+6,cy+ch-17,p,0xb0c0d0,-1,1);
  char s[28],t[12]; scpy(s,"Ln ",28); scat(s,utoa(R+1,t),28); scat(s," Col ",28); scat(s,utoa(C+1,t),28); text(cx+cw-txw(s)-6,cy+ch-17,s,0xb0c0d0,-1,1); }
// Calculadora (inteiros com 3 casas decimais, sem libgcc)
typedef struct{int acc,op,fresh;char ent[16];}Calc; static Calc cl[2];
static const struct{char k;u8 r,c,s;const char*l;}cb[]={{'C',0,0,1,"C"},{'<',0,1,1,"<"},{'N',0,2,1,"+/-"},{'/',0,3,1,"/"},{'7',1,0,1,"7"},{'8',1,1,1,"8"},{'9',1,2,1,"9"},{'*',1,3,1,"*"},
 {'4',2,0,1,"4"},{'5',2,1,1,"5"},{'6',2,2,1,"6"},{'-',2,3,1,"-"},{'1',3,0,1,"1"},{'2',3,1,1,"2"},{'3',3,2,1,"3"},{'+',3,3,1,"+"},{'0',4,0,1,"0"},{'.',4,1,1,"."},{'=',4,2,2,"="}};
