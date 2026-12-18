static int cparse(const char*s){ int neg=0,v=0,fr=0,fd=0; if(*s=='-'){neg=1;s++;} for(;*s&&*s!='.';s++)v=v*10+(*s-'0'); if(*s=='.')for(s++;*s&&fd<3;s++,fd++)fr=fr*10+(*s-'0'); while(fd<3){fr*=10;fd++;} v=v*1000+fr; return neg?-v:v; }
static void cfmt(int v,char*o){ int neg=v<0,n=0; u32 u=neg?-(u32)v:(u32)v; char t[12]; if(neg)o[n++]='-'; utoa(u/1000,t); for(int i=0;t[i];i++)o[n++]=t[i]; u32 f=u%1000;
  if(f){ char d[3]={'0'+f/100,'0'+f/10%10,'0'+f%10}; int l=3; while(l>0&&d[l-1]=='0')l--; o[n++]='.'; for(int i=0;i<l;i++)o[n++]=d[i]; } o[n]=0; }
static int muldiv(u32 a,u32 b,u32 c,u32*r){ u32 hi,lo; __asm__("mull %3":"=a"(lo),"=d"(hi):"0"(a),"r"(b):"cc"); if(hi>=c)return 0; __asm__("divl %4":"=a"(*r),"=d"(hi):"0"(lo),"1"(hi),"r"(c):"cc"); return 1; }
static int capply(int a,int op,int b,int*err){ int r;
  if(op=='+'){ if(__builtin_add_overflow(a,b,&r))*err=1; return r; } if(op=='-'){ if(__builtin_sub_overflow(a,b,&r))*err=1; return r; }
  u32 ua=a<0?-(u32)a:(u32)a,ub=b<0?-(u32)b:(u32)b,q=0; int neg=(a<0)!=(b<0);
  if(op=='*'){ if(!muldiv(ua,ub,1000,&q)||q>0x7fffffff){*err=1;return 0;} } else { if(!b||!muldiv(ua,1000,ub,&q)||q>0x7fffffff){*err=1;return 0;} }
  return neg?-(int)q:(int)q; }
static void cpress(Calc*c,int k){ int err=0;
  if(c->ent[0]=='E'){ c->acc=c->op=0;c->fresh=1;scpy(c->ent,"0",16); }
  if((k>='0'&&k<='9')||k=='.'){ if(c->fresh){c->ent[0]=0;c->fresh=0;} int l=slen(c->ent),dot=-1,neg=c->ent[0]=='-'; for(int i=0;i<l;i++)if(c->ent[i]=='.')dot=i;
    if(k=='.'){ if(dot>=0)return; if(l==neg)c->ent[l++]='0'; c->ent[l++]='.'; c->ent[l]=0; return; }
    if(dot>=0?l-dot-1>=3:l-neg>=6)return; if(dot<0&&l-neg==1&&c->ent[neg]=='0')l--; c->ent[l++]=k; c->ent[l]=0; return; }
  if(k=='+'||k=='-'||k=='*'||k=='/'){ if(!c->op||!c->fresh){ int v=cparse(c->ent); c->acc=c->op?capply(c->acc,c->op,v,&err):v; } c->op=k; c->fresh=1; if(err){scpy(c->ent,"Erro",16);return;} cfmt(c->acc,c->ent); return; }
  if(k=='='){ if(c->op&&!c->fresh)c->acc=capply(c->acc,c->op,cparse(c->ent),&err); else if(!c->op)c->acc=cparse(c->ent); c->op=0;c->fresh=1; if(err){scpy(c->ent,"Erro",16);return;} cfmt(c->acc,c->ent); return; }
  if(k=='C'){c->acc=c->op=0;c->fresh=1;scpy(c->ent,"0",16);}
  else if(k=='<'){ if(c->fresh)return; int l=slen(c->ent); if(l)c->ent[--l]=0; if(!l||(l==1&&c->ent[0]=='-'))scpy(c->ent,"0",16); }
  else if(k=='N'){ if(c->ent[0]=='-')memmove(c->ent,c->ent+1,slen(c->ent)); else if(!(c->ent[0]=='0'&&!c->ent[1])&&slen(c->ent)<14){ memmove(c->ent+1,c->ent,slen(c->ent)+1); c->ent[0]='-'; } c->fresh=0; } }
static void dcalc(Win*w,int cx,int cy,int cw,int ch){ Calc*c=&cl[w->ti]; fill(cx,cy,cw,ch,0x232a35); fill(cx+6,cy+6,cw-12,38,0x101418); box(cx+6,cy+6,cw-12,38,0x4a5160);
  text(cx+cw-12-slen(c->ent)*16-2,cy+13,c->ent,0xffffff,-1,2);
  for(unsigned i=0;i<sizeof cb/sizeof*cb;i++){ int bx=cx+6+cb[i].c*58,by=cy+50+cb[i].r*38,bw=54+(cb[i].s-1)*58,k=cb[i].k; u32 col=k=='C'?0xa84a4a:k=='='?0x3b8f55:(k=='+'||k=='-'||k=='*'||k=='/')?acc:0x39414d;
    fill(bx,by,bw,34,col); box(bx,by,bw,34,0x7d8896); int l=txw(cb[i].l); text(bx+(bw-l)/2,by+9,cb[i].l,0xffffff,-1,1); } }
// Arquivos
#define FN 80
typedef struct{char path[96],prev[96],st[40];char n[FN][64];u8 d[FN];int ne,sel,top;long last;int ren,arm;char rn[64],old[64];long sz[FN];int sortk,hid;Hist hs;char ta[16];long ta_t;int view,cols,vr;}Fm; static Fm fm[3];
