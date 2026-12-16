static void cfg_load(void); static void tasks_refresh(int tab);
// ---------- instalador ----------
static int ilive,istep,idisk,ipct=100,iblk,iprog,imib[4];
static const char*isteps[]={"Bem-vindo","Disco","Particao","Resumo","Instalar","Fim"};
static void iopen(void){ istep=0;idisk=-1;ipct=100;for(int k=0;k<4;k++){long r=S3(500,0,k,0);imib[k]=r>0?r:0;if(imib[k]&&idisk<0)idisk=k;} }
static void inext(void){ if(istep==4)return; if(istep==5){istep=0;return;} if(istep>=1&&idisk<0)return; istep++; if(istep==4){iblk=0;iprog=0;} }
static void itick(void){ long r=S3(500,1,idisk,iblk|(ipct<<24)); iblk++; if(r<0||r>100){iprog=-1;istep=5;} else {iprog=r;if(r==100)istep=5;} }
static void dinst(int cx,int cy,int cw,int ch){ char b[12]; int x=cx+166;
  fill(cx,cy,cw,ch,0x1c2530); fill(cx,cy,150,ch,0x14202e); icon32(cx+59,cy+18,IC32_INST);
  for(int k=0;k<6;k++){ if(k==istep)fill(cx,cy+72+k*28,150,26,acc); icon(cx+10,cy+77+k*28,((const u8[]){IC_ABOUT,IC_DISK,IC_UTIL,IC_FILE,IC_SAVE,IC_EXIT})[k]); text(cx+32,cy+77+k*28,isteps[k],k==istep?0xffffff:0xb0c0d0,-1,1); }
  if(istep==0){ text(x,cy+40,"Instalar o Ferrix",0xffffff,-1,2); text(x,cy+96,"Copia o sistema para um disco",0xb0c0d0,-1,1); text(x,cy+116,"e cria a particao /home.",0xb0c0d0,-1,1); }
  else if(istep==1){ text(x,cy+30,"Escolha o disco",0xffffff,-1,2); int n=0;
    for(int k=0;k<4;k++)if(imib[k]){ fill(x,cy+80+k*36,330,28,k==idisk?acc:0x26313f); icon(x+8,cy+86+k*36,IC_DISK); text(x+30,cy+86+k*36,"Disco",0xffffff,-1,1); text(x+78,cy+86+k*36,utoa(k,b),0xffffff,-1,1); text(x+110,cy+86+k*36,utoa(imib[k],b),0xffffff,-1,1); text(x+190,cy+86+k*36,"MiB",0xffffff,-1,1); n++; }
    if(!n)text(x,cy+90,"Nenhum disco disponivel.",0xff8080,-1,1); }
  else if(istep==2){ text(x,cy+30,"Particionar",0xffffff,-1,2); static const char*o[]={"Disco inteiro","Metade do disco","Um quarto do disco"}; static const int v[]={100,50,25};
    for(int k=0;k<3;k++){ fill(x,cy+80+k*36,330,28,v[k]==ipct?acc:0x26313f); text(x+10,cy+86+k*36,o[k],0xffffff,-1,1); } }
  else if(istep==3){ text(x,cy+30,"Resumo",0xffffff,-1,2); text(x,cy+90,"Disco:",0xb0c0d0,-1,1); text(x+64,cy+90,utoa(idisk,b),0xffffff,-1,1); text(x+90,cy+90,utoa(imib[idisk],b),0xffffff,-1,1); text(x+170,cy+90,"MiB",0xffffff,-1,1);
    text(x,cy+116,"/home usa (%):",0xb0c0d0,-1,1); text(x+128,cy+116,utoa(ipct,b),0xffffff,-1,1);
    text(x,cy+170,"TUDO neste disco sera apagado.",0xff8080,-1,1); }
  else if(istep==4){ text(x,cy+30,"Instalando...",0xffffff,-1,2); fill(x,cy+120,330,14,0x26313f); fill(x,cy+120,330*iprog/100,14,acc); text(x,cy+150,"Nao desligue.",0xb0c0d0,-1,1); }
  else if(iprog<0){ text(x,cy+60,"Falhou.",0xff8080,-1,2); text(x,cy+116,"Erro ao ler ou gravar o disco.",0xb0c0d0,-1,1); }
  else { text(x,cy+60,"Tudo pronto.",0xffffff,-1,2); text(x,cy+116,"O Ferrix foi instalado.",0xb0c0d0,-1,1); text(x,cy+136,"Desligue, tire o pendrive e ligue.",0xb0c0d0,-1,1); }
  if(istep!=4){ fill(cx+cw-126,cy+ch-42,110,28,acc); text(cx+cw-116,cy+ch-36,istep==3?"Instalar":istep==5?"Inicio":"Avancar",0xffffff,-1,1); icon(cx+cw-38,cy+ch-36,istep==3?IC_SAVE:istep==5?IC_HOME:IC_NEXT); }
  if(istep>0&&istep<4){ fill(cx+cw-246,cy+ch-42,110,28,0x26313f); icon(cx+cw-238,cy+ch-36,IC_BACK); text(cx+cw-214,cy+ch-36,"Voltar",0xffffff,-1,1); } }
static void iclick(int cx,int cy,int cw,int ch){
  if(istep!=4&&my>=cy+ch-42&&my<cy+ch-14){ if(mx>=cx+cw-126&&mx<cx+cw-16)inext(); else if(istep>0&&istep<4&&mx>=cx+cw-246&&mx<cx+cw-136)istep--; }
  else if(mx>=cx+166&&mx<cx+496&&my>=cy+80){ int k=(my-cy-80)/36; if(istep==1&&k<4&&imib[k])idisk=k; if(istep==2&&k<3)ipct=k==0?100:k==1?50:25; }
  damage(0,0,W,H); }
