static void tnl(Term*t){ if(t->n==TL){memmove(t->l,t->l+1,(TL-1)*TC);memmove(t->pl,t->pl+1,TL-1);memmove(t->co,t->co+1,(TL-1)*sizeof t->co[0]);t->n--;} memset(t->l[t->n],0,TC);memset(t->co[t->n],0,sizeof t->co[0]);t->pl[t->n]=0;t->n++;t->cx=0; }
// cores ANSI: ESC[0m, 30-37, 90-97 e 38;5;N (256 cores). co[][] guarda indice+1 (0 = cor padrao).
static void sgr(Term*t,int v){ if(t->e38==1){t->e38=v==5?2:0;return;} if(t->e38==2){t->col=(v&255)+1;t->e38=0;return;}
  if(v==38)t->e38=1; else if(v==0||v==39)t->col=0; else if(v>=30&&v<=37)t->col=v-30+1; else if(v>=90&&v<=97)t->col=v-90+9; }
static void tc(Term*t,int c){ if(c==27){t->es=1;return;} if(t->es==1){t->es=c=='['?2:0;t->ep=0;t->e38=0;return;}
  if(t->es){ if(c>='0'&&c<='9'){if(t->ep<1000)t->ep=t->ep*10+c-'0';return;} if(c==';'){sgr(t,t->ep);t->ep=0;return;} if(c=='m')sgr(t,t->ep); t->es=0;return; }
  if(c=='\n'){tnl(t);return;} if(t->cx>=78)tnl(t); t->co[t->n-1][t->cx]=t->col; t->l[t->n-1][t->cx++]=(char)c; }
static u32 pal256(int i){ static const u32 b[16]={0x5c6370,0xe06c75,0x98c379,0xe5c07b,0x61afef,0xc678dd,0x56b6c2,0xd0d0d0,0x8a919e,0xff7b86,0xb5e890,0xffd98a,0x7cc4ff,0xe29cff,0x70e0ee,0xffffff};
  if(i<16)return b[i]; if(i>=232){u32 g=8+(i-232)*10;return g*0x010101;} i-=16; static const u8 l[6]={0,95,135,175,215,255}; return l[i/36]<<16|l[i/6%6]<<8|l[i%6]; }
static void ts(Term*t,const char*s){for(;*s;s++)tc(t,*s);}
static void tprompt(Term*t){ const char*h=home_(),*c=t->cwd; int i=0; while(h[i]&&c[i]==h[i])i++;
  ts(t,uid_==0?"root":uid_==1000?"live":"user");ts(t,"@ferrix:");
  if(!h[i]&&(!c[i]||c[i]=='/')){ts(t,"~");ts(t,c+i);} else ts(t,c);
  ts(t,uid_==0?"# ":"$ ");t->pc=t->cx;t->pl[t->n-1]=t->pc; }
