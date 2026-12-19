// ---------- janelas ----------
typedef struct{int used,x,y,w,h,type,min,max,sx,sy,sw,sh,ti;char title[24];}Win;
typedef struct{char l[TL][TC];unsigned char pl[TL];int n,cx,pc;char cwd[96];unsigned short co[TL][TC],col;int es,ep,e38;}Term; static int uid_;
static const char*home_(void){return uid_==0?"/root":"/home/live";}
static Win ws[MAXW]; static int zo[MAXW],nz,focus=-1; static Term tm[MAXT]; static int quit_req;
static int mx,my; static int menu_open,menu_start;       // menu_open = niveis abertos (0 fechado, 1 raiz, 2 raiz+submenu)
enum{A_NONE,A_TERM,A_CLOCK,A_ABOUT,A_KBD,A_QUIT,A_FILES,A_NOTES,A_CALC,A_WMAX,A_WMIN,A_WCLOSE,A_THEME,A_WP0,A_APPEAR=A_WP0+8,A_TASKS,A_GBA,A_GBA2,A_OFF,A_REBOOT,A_SUSP,A_F3D1,A_F3D2,A_RC};
static int mwin,dk=-1,tw=-1; static long dt,tl;
typedef struct{const char*t;int ic,act;const void*sub;}MI; typedef struct{const MI*it;int x,y,w,h,sel;}Mn; static Mn mn[2];
#define SEP(m) ((m)->t[0]=='-'&&!(m)->t[1])
static int mih(const MI*m){return SEP(m)?7:22;}
static int wicon(int t){return t==T_TERM?IC_TERM:t==T_CLOCK?IC_CLOCK:t==T_NOTES?IC_NOTES:t==T_CALC?IC_CALC:t==T_FILES?IC_FILES:t==T_APPEAR?IC_SYS:t==T_TASKS?IC_TASKS:t==T_INST?IC_INST:t==T_GBA?IC_GAME:IC_ABOUT;}
static const MI m_acc[]={{"Notas",IC_NOTES,A_NOTES,0},{"Calculadora",IC_CALC,A_CALC,0},{"Relogio",IC_CLOCK,A_CLOCK,0},{0}};
static const MI m_sys[]={{"Terminal",IC_TERM,A_TERM,0},{"Arquivos",IC_FILES,A_FILES,0},{"Gerenciador de Tarefas",IC_TASKS,A_TASKS,0},{0}};
static const MI m_win[]={{"Maximizar/Restaurar",IC_UP,A_WMAX,0},{"Minimizar",IC_BACK,A_WMIN,0},{"-",0,0,0},{"Fechar",IC_DEL,A_WCLOSE,0},{0}};
// menu do botao direito no app de arquivos (acoes 150..155)
static MI m_ow[12];
static const MI m_file[]={{"Abrir",IC_FILES,150,0},{"Abrir com",IC_FILES,0,m_ow},{"-",0,0,0},{"Copiar   Ctrl+C",IC_FILE,151,0},{"Recortar Ctrl+X",IC_FILE,152,0},{"Colar    Ctrl+V",IC_NEWDIR,153,0},{"-",0,0,0},{"Renomear    F2",IC_FILE,156,0},{"Excluir",IC_DEL,154,0},{"Nova pasta",IC_NEWDIR,155,0},{"-",0,0,0},{"Restaurar (lixeira)",IC_UP,157,0},{"Esvaziar lixeira",IC_DEL,158,0},{0}};
#define ND 5   // icones da area de trabalho: 0 Home, 1 Terminal, 2 Notas, 3 Lixeira, 4 Instalador (so no live)
#define DOK(k) ((k)!=4||ilive)
static const u8 dic[ND]={IC32_HOME,IC32_TERM,IC32_NOTES,IC32_TRASH,IC32_INST}; static int dpx[ND]={64,64,64,64,64},dpy[ND]={24,112,200,288,376},dsel=-1,dmv; static const char*dlb[ND]={"Home","Terminal","Notas","Lixeira","Instalador"};
static void dtrash(int x,int y){ fill(x+12,y+1,8,3,0x8a94a4); fill(x+5,y+4,22,3,0xaab4c4); fill(x+7,y+8,18,22,0xc6cedb); for(int i=0;i<3;i++)fill(x+11+i*5,y+11,2,15,0x7d889a); fill(x+7,y+29,18,2,0x8a94a4); }   // lixeira desenhada por codigo
static const MI m_f3d[]={{"Cubo",IC_GAME,A_F3D1,0},{"Corredor",IC_GAME,A_F3D2,0},{0}};
static const MI m_root[]={{"Terminal",IC_TERM,A_TERM,0},{"Arquivos",IC_FILES,A_FILES,0},{"Notas",IC_NOTES,A_NOTES,0},{"Calculadora",IC_CALC,A_CALC,0},{"GBA",IC_GAME,A_GBA,0},{"Rustcraft",IC_GAME,A_RC,0},{"Demos 3D",IC_GAME,0,m_f3d},{"-",0,0,0},
 {"Acessorios",IC_ACC,0,m_acc},{"Sistema",IC_UTIL,0,m_sys},{"Ajustes",IC_SYS,A_APPEAR,0},{"-",0,0,0},{"Apagar a tela",IC_SCREEN,A_SUSP,0},{"Reiniciar",IC_REBOOT,A_REBOOT,0},{"Desligar",IC_POWER,A_OFF,0},{"Sair",IC_EXIT,A_QUIT,0},{0}};
static long ms(void); static int bl=1;
// ajustes (P15, ver config.c): repeticao de tecla, ponteiro, apagar tela, fuso
static int rep_delay=400,rep_rate=35,mvel=4,mouse_left,mouse_accel=1,idle_min,tz_h,lastact;
static u32 now(void){return (u32)S1(13,0)+(u32)(tz_h*3600);}
static void two(char*o,int v){o[0]='0'+v/10%10;o[1]='0'+v%10;}
static void clockstr(char*o,int secs){u32 t=now();o[0]=0;two(o,t/3600%24);o[2]=':';two(o+3,t/60%60);if(secs){o[5]=':';two(o+6,t%60);o[8]=0;}else o[5]=0;}

