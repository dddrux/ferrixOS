// ---------- comandos do rxterm ----------
static void tnum(Term*t,u32 v){char b[12];ts(t,utoa(v,b));}
static int ftint(const char*n){ const char*e=0; for(;*n;n++)if(*n=='.')e=n+1; if(!e)return 0;
  if(seq(e,"png")||seq(e,"jpg")||seq(e,"ppm")||seq(e,"bmp"))return 14; if(seq(e,"wav")||seq(e,"mp3"))return 15;
  if(seq(e,"tar")||seq(e,"fpk")||seq(e,"zip"))return 10; if(seq(e,"sh")||seq(e,"ko")||seq(e,"elf"))return 11; if(seq(e,"txt")||seq(e,"md"))return 12; return 0; }
static void cmd_ls(Term*t,const char*p){ long fd=S2(5,p,0x10000); if(fd<0){ts(t,"ls: erro ao abrir\n");return;}
  static char buf[2048]; int col=0; long n; while((n=S3(220,fd,buf,sizeof buf))>0){ for(int o=0;o<n;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; u8 ty=buf[o+18]; o+=rl;
    if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; int l=slen(nm)+(ty==4)+2; if(col+l>76){tc(t,'\n');col=0;} t->col=ty==4?13:ftint(nm); ts(t,nm);if(ty==4)tc(t,'/'); t->col=0; ts(t,"  ");col+=l; } }
  if(col)tc(t,'\n'); S1(6,fd); }
static void cmd_cat(Term*t,const char*p){ long fd=S2(5,p,0); if(fd<0){ts(t,"cat: arquivo nao encontrado\n");return;} char b[256];long n;
  while((n=S3(3,fd,b,sizeof b))>0)for(int i=0;i<n;i++){u8 c=b[i];tc(t,(c=='\n'||c==27||(c>=32&&c<127))?c:'.');} t->es=0;t->col=0; if(t->cx)tc(t,'\n'); S1(6,fd); }
static void modo_externo(void);
// programa externo: saida vai para /tmp/cmd.out e e mostrada quando ele termina
static void cmd_ext(Term*t,char**av,int ac){ char*a[9]; for(int i=0;i<ac;i++)a[i]=av[i]; a[ac]=0; char*ev[1]={0};
  long pid=S0(2); if(pid==0){ long f=S3(5,"/tmp/cmd.out",0x241,0644); if(f>=0)S2(63,f,1); S3(11,"/home/live/xrandr",a,ev); S3(11,"/bin/xrandr",a,ev); S1(1,127); }
  int st=0; if(pid<0||S3(114,pid,&st,0)!=pid){ ts(t,"erro ao executar\n"); return; }
  if((st>>8)==127)ts(t,"xrandr: nao instalado\n"); else cmd_cat(t,"/tmp/cmd.out");
  modo_externo(); damage(0,0,W,H); } // ao sair, quem abriu /dev/fb0 faz o kernel pintar o console por cima: redesenha tudo
static void power(int a);
static int blocked(const char*c){ static const char*b[]={"browse","init","telinit","wallpaper","view","usertest","diag","f3dbench","accel",0}; for(int i=0;b[i];i++)if(seq(c,b[i]))return 1; return 0; }
// qualquer outro comando do tty roda no shell do kernel (syscall 503) num filho; saida em /tmp/cmd.out. Espera ate ~8 s sem travar para sempre.
static void cmd_kernel(Term*t,char**av,int ac){ static char ln[300],ob[32768]; int n=0; for(int i=0;i<ac;i++){ for(char*p=av[i];*p&&n<290;)ln[n++]=*p++; if(i+1<ac&&n<290)ln[n++]=' '; } ln[n]=0;
  long pid=S0(2); if(pid==0){ long r=S3(503,ln,ob,sizeof ob-1); long f=S3(5,"/tmp/cmd.out",0x241,0644); if(f>=0&&r>0)S3(4,f,ob,r); S1(1,r<0?1:0); }
  if(pid<0){ ts(t,"erro ao executar\n"); return; }
  int st=0; long w=0; for(int k=0;k<400;k++){ w=S3(114,pid,&st,1); if(w==pid||w==-10)break; long tq[2]={0,20000000}; S2(162,tq,0); }
  if(w!=pid&&w!=-10){ S2(37,pid,9); S3(114,pid,&st,1); ts(t,"tempo esgotado (8 s): comando interrompido\n"); return; }
  if(w==pid&&(st&127)){ ts(t,"o comando travou (veja o FERRIX.LOG)\n"); return; }
  cmd_cat(t,"/tmp/cmd.out"); }
static void run_cmd(Term*t,char*line){
  { char*p=line; while(*p==' ')p++; if(p[0]=='s'&&p[1]=='u'&&p[2]=='d'&&p[3]=='o'&&(p[4]==' '||!p[4])){ p+=4; while(*p==' ')p++; if(!*p){ ts(t,"uso: sudo comando [args]\n"); return; }
      if(uid_==0){ run_cmd(t,p); return; } if(S1(496,1)<0){ ts(t,"sudo: sem permissao\n"); return; } run_cmd(t,p); S1(496,0); return; } }
  char*av[8];int ac=0;for(char*p=line;*p&&ac<8;){while(*p==' ')p++;if(!*p)break;av[ac++]=p;while(*p&&*p!=' ')p++;if(*p)*p++=0;} if(!ac)return;
  S1(12,t->cwd); const char*c=av[0];
  if(seq(c,"help"))ts(t,"help sudo cores clear echo pwd cd ls cat mkdir rm touch date uname uptime term clock files notes calc about xrandr exit\n+ os demais comandos do tty (ps free ifconfig ping lspci dmesg cp mv wifi ...)\n");
  else if(seq(c,"clear")){t->n=0;tnl(t);}
  else if(seq(c,"echo")){for(int i=1;i<ac;i++){ts(t,av[i]);if(i<ac-1)tc(t,' ');}tc(t,'\n');}
  else if(seq(c,"cores")){ for(int i=0;i<256;i++){ t->col=i+1; tc(t,'#'); tc(t,'#'); if(i==15||(i>15&&(i-15)%36==0))tc(t,'\n'); } t->col=0; tc(t,'\n'); }
  else if(seq(c,"pwd")){ts(t,t->cwd);tc(t,'\n');}
  else if(seq(c,"cd")){ const char*d=ac>1?av[1]:home_(); if(S1(12,d)<0)ts(t,"cd: diretorio invalido\n"); else S2(183,t->cwd,sizeof t->cwd); }
  else if(seq(c,"ls"))cmd_ls(t,ac>1?av[1]:".");
  else if(seq(c,"cat")){ if(ac<2)ts(t,"uso: cat arquivo\n"); else cmd_cat(t,av[1]); }
  else if(seq(c,"mkdir")){ if(ac<2||S1(39,av[1])<0)ts(t,"mkdir: falhou\n"); }
  else if(seq(c,"rm")){ if(ac<2||S1(10,av[1])<0)ts(t,"rm: falhou\n"); }
  else if(seq(c,"touch")){ if(ac<2)ts(t,"uso: touch arquivo\n"); else { long f=S3(5,av[1],0x41,0644); if(f<0)ts(t,"touch: falhou\n"); else S1(6,f);} }
  else if(seq(c,"date")){char b[12];clockstr(b,1);ts(t,b);tc(t,'\n');}
  else if(seq(c,"uname")&&ac==1){ts(t,"Ferrix i686 (rx)\n");}
  else if(seq(c,"uptime")){ char b[24]; long ts_[2]; S2(265,0,ts_); tnum(t,ts_[0]);ts(t," segundos\n"); (void)b; }
  else if(seq(c,"term")||seq(c,"xterm"))add_win(T_TERM);
  else if(seq(c,"clock"))add_win(T_CLOCK);
  else if(seq(c,"files"))add_win(T_FILES); else if(seq(c,"notes"))add_win(T_NOTES); else if(seq(c,"calc"))add_win(T_CALC);
  else if(seq(c,"about")){ int k=add_win(T_APPEAR); if(k>=0)ws[k].ti=5; }
  else if(seq(c,"xrandr"))cmd_ext(t,av,ac);
  else if(seq(c,"exit"))t->pc=-1;
  else if(seq(c,"reboot"))power(A_REBOOT); else if(seq(c,"poweroff")||seq(c,"halt")||seq(c,"shutdown"))power(A_OFF);
  else if(seq(c,"startx"))ts(t,"startx: ja esta no ambiente grafico\n");
  else if(blocked(c)){ ts(t,c); ts(t,": interativo/tela cheia, rode no tty (Ctrl+Alt+F1)\n"); }
  else cmd_kernel(t,av,ac); }
static void term_key(int wi,int code){ Win*w=&ws[wi]; Term*t=&tm[w->ti]; int n0=t->n;
  if(code==28){ char line[TC];int n=t->cx-t->pc;if(n<0)n=0; memcpy(line,t->l[t->n-1]+t->pc,n);line[n]=0; tnl(t); run_cmd(t,line); if(t->pc==-1){close_win(wi);return;} tprompt(t); }
  else if(code==14){ if(t->cx>t->pc){t->cx--;t->l[t->n-1][t->cx]=0;} }
  else { int ch=kmap[abnt2][shift][code]; if(altgr&&abnt2){ if(code==16)ch='/'; else if(code==17)ch='?'; }
    if(caps&&ch>='a'&&ch<='z')ch-=32; else if(caps&&ch>='A'&&ch<='Z')ch+=32;
    if(ctrl){ if(ch=='l'||ch=='L'){t->n=0;tnl(t);tprompt(t);} else if(ch=='c'||ch=='C'){tc(t,'^');tc(t,'C');tnl(t);tprompt(t);} else ch=0; }
    if(ch&&t->cx<TC-3)tc(t,ch); }
  if(code!=28&&!ctrl&&t->n==n0&&!w->min){ int cw=w->w-4,ch2=w->h-TH-2,rows=(ch2-4)/16; if(rows<1)rows=1; int s=t->n-rows; if(s<0)s=0; damage(w->x+2,w->y+TH+2+(t->n-1-s)*16,cw,16); }   // so digitou/apagou: redesenha apenas a linha do prompt (antes: janela inteira)
  else wdamage(wi); }

