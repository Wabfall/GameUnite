// The made-up games' texts in the interface's languages: genre names, the pitch per genre (games.ts › PITCH is
// the English one) and the note saying the game is made up. The README screenshots stay in English; the
// communication kit films the app in every language and builds the library in that language
// (makeReadmeLibrary(root, browser, lang)). Plain data, machine-translated like the interface's beta languages.
import type { Genre } from "./art";
import { PITCH } from "./games";

interface GameTexts {
  genre: Record<Genre, string>;
  pitch: Record<Genre, string>;
  madeUp: (name: string) => string;
}

const T: Record<string, GameTexts> = {
  fr: {
    genre: {
      Platform: "Plateforme",
      Racing: "Course",
      Puzzle: "Réflexion",
      Adventure: "Aventure",
      "Action RPG": "Action-RPG",
      "Shoot'em up": "Shoot'em up",
      Sports: "Sport",
      Fighting: "Combat",
      Strategy: "Stratégie",
    },
    pitch: {
      Platform:
        "Cours, saute et plane dans des mondes dessinés à la main pleins de secrets, seul ou avec un ami sur le canapé.",
      Racing:
        "Douze circuits, écran partagé et un rival qui ne freine jamais : tiens ta trajectoire jusqu'au dernier virage.",
      Puzzle: "Assemble, empile et vide le plateau avant qu'il ne déborde, puis défie un ami en face à face.",
      Adventure:
        "Explore un monde paisible, parle à ceux qui y vivent et découvre ce qui s'est passé, un indice à la fois.",
      "Action RPG":
        "Forge ton équipement, apprends de nouveaux sorts et fraie-toi un chemin dans les donjons en temps réel.",
      "Shoot'em up":
        "Faufile-toi entre les pluies de balles, améliore ton vaisseau et abats des boss géants, crédit après crédit.",
      Sports: "Choisis une équipe, apprends les astuces et enchaîne des matchs rapides entre amis sur le même écran.",
      Fighting:
        "Huit combattants, leurs coups et leurs combos : deux manches gagnantes, le vainqueur garde la manette.",
      Strategy: "Déplace tes troupes tour par tour, tiens les ponts et déjoue une armée rivale.",
    },
    madeUp: (n) => `(${n} est un jeu inventé pour les captures d'écran de GameUnite.)`,
  },
  de: {
    genre: {
      Platform: "Jump'n'Run",
      Racing: "Rennspiel",
      Puzzle: "Puzzle",
      Adventure: "Abenteuer",
      "Action RPG": "Action-RPG",
      "Shoot'em up": "Shoot'em up",
      Sports: "Sport",
      Fighting: "Kampfspiel",
      Strategy: "Strategie",
    },
    pitch: {
      Platform:
        "Lauf, spring und gleite durch handgezeichnete Welten voller Geheimnisse, allein oder mit Freunden auf dem Sofa.",
      Racing:
        "Zwölf Strecken, geteilter Bildschirm und ein Rivale, der nie bremst: Halte die Linie bis zur letzten Kurve.",
      Puzzle: "Kombiniere, stapele und räume das Feld, bevor es voll ist, und fordere dann einen Freund heraus.",
      Adventure:
        "Erkunde eine stille Welt, sprich mit den Menschen dort und finde heraus, was geschehen ist, Hinweis für Hinweis.",
      "Action RPG": "Schmiede deine Ausrüstung, lerne neue Zauber und kämpfe dich in Echtzeit durch Dungeons.",
      "Shoot'em up": "Weiche Kugelhageln aus, rüste dein Schiff auf und besiege riesige Bosse, Credit für Credit.",
      Sports: "Wähl ein Team, lerne die Tricks und spiel schnelle Partien gegen Freunde am selben Bildschirm.",
      Fighting: "Acht Kämpfer mit eigenen Moves und Combos: Zwei Gewinnrunden, der Sieger behält den Controller.",
      Strategy: "Zieh deine Truppen Runde für Runde, halte die Brücken und überliste eine feindliche Armee.",
    },
    madeUp: (n) => `(${n} ist ein erfundenes Spiel für die Screenshots von GameUnite.)`,
  },
  es: {
    genre: {
      Platform: "Plataformas",
      Racing: "Carreras",
      Puzzle: "Puzle",
      Adventure: "Aventura",
      "Action RPG": "RPG de acción",
      "Shoot'em up": "Shoot'em up",
      Sports: "Deportes",
      Fighting: "Lucha",
      Strategy: "Estrategia",
    },
    pitch: {
      Platform: "Corre, salta y planea por mundos dibujados a mano llenos de secretos, solo o con un amigo en el sofá.",
      Racing: "Doce circuitos, pantalla dividida y un rival que nunca frena: mantén la trazada hasta la última curva.",
      Puzzle: "Combina, apila y vacía el tablero antes de que se llene, y luego reta a un amigo cara a cara.",
      Adventure: "Explora un mundo tranquilo, habla con quienes viven allí y descubre qué pasó, pista a pista.",
      "Action RPG": "Forja tu equipo, aprende nuevos hechizos y ábrete paso por mazmorras en tiempo real.",
      "Shoot'em up": "Esquiva tormentas de balas, mejora tu nave y derriba jefes gigantes, crédito a crédito.",
      Sports: "Elige un equipo, aprende los trucos y juega partidos rápidos con amigos en la misma pantalla.",
      Fighting: "Ocho luchadores con sus golpes y combos: al mejor de tres asaltos, quien gana se queda el mando.",
      Strategy: "Mueve tus tropas turno a turno, defiende los puentes y supera a un ejército rival.",
    },
    madeUp: (n) => `(${n} es un juego inventado para las capturas de GameUnite).`,
  },
  it: {
    genre: {
      Platform: "Piattaforme",
      Racing: "Corse",
      Puzzle: "Rompicapo",
      Adventure: "Avventura",
      "Action RPG": "GDR d'azione",
      "Shoot'em up": "Sparatutto",
      Sports: "Sport",
      Fighting: "Picchiaduro",
      Strategy: "Strategia",
    },
    pitch: {
      Platform: "Corri, salta e plana in mondi disegnati a mano pieni di segreti, da solo o con un amico sul divano.",
      Racing:
        "Dodici circuiti, schermo condiviso e un rivale che non frena mai: tieni la traiettoria fino all'ultima curva.",
      Puzzle: "Abbina, impila e svuota il tabellone prima che si riempia, poi sfida un amico faccia a faccia.",
      Adventure: "Esplora un mondo tranquillo, parla con chi ci vive e scopri cosa è successo, un indizio alla volta.",
      "Action RPG":
        "Forgia il tuo equipaggiamento, impara nuovi incantesimi e fatti strada nei dungeon in tempo reale.",
      "Shoot'em up":
        "Schiva tempeste di proiettili, potenzia la tua nave e abbatti boss giganti, un credito alla volta.",
      Sports: "Scegli una squadra, impara i trucchi e gioca partite veloci con gli amici sullo stesso schermo.",
      Fighting: "Otto lottatori con mosse e combo: al meglio dei tre round, chi vince tiene il controller.",
      Strategy: "Muovi le tue truppe turno dopo turno, tieni i ponti e supera in astuzia un esercito rivale.",
    },
    madeUp: (n) => `(${n} è un gioco inventato per gli screenshot di GameUnite.)`,
  },
  pt: {
    genre: {
      Platform: "Plataforma",
      Racing: "Corrida",
      Puzzle: "Quebra-cabeça",
      Adventure: "Aventura",
      "Action RPG": "RPG de ação",
      "Shoot'em up": "Shoot'em up",
      Sports: "Esportes",
      Fighting: "Luta",
      Strategy: "Estratégia",
    },
    pitch: {
      Platform: "Corra, pule e plane por mundos desenhados à mão cheios de segredos, sozinho ou com um amigo no sofá.",
      Racing: "Doze pistas, tela dividida e um rival que nunca freia: segure a linha até a última curva.",
      Puzzle: "Combine, empilhe e limpe o tabuleiro antes que ele encha, depois desafie um amigo cara a cara.",
      Adventure:
        "Explore um mundo tranquilo, converse com quem vive lá e descubra o que aconteceu, uma pista de cada vez.",
      "Action RPG": "Forje seu equipamento, aprenda novos feitiços e abra caminho por masmorras em tempo real.",
      "Shoot'em up": "Desvie de chuvas de balas, melhore sua nave e derrube chefes gigantes, uma ficha de cada vez.",
      Sports: "Escolha um time, aprenda os truques e jogue partidas rápidas com amigos na mesma tela.",
      Fighting: "Oito lutadores com seus golpes e combos: melhor de três rounds, quem vence fica com o controle.",
      Strategy: "Mova suas tropas turno a turno, segure as pontes e supere um exército rival.",
    },
    madeUp: (n) => `(${n} é um jogo inventado para as capturas de tela do GameUnite.)`,
  },
  nl: {
    genre: {
      Platform: "Platformer",
      Racing: "Racen",
      Puzzle: "Puzzel",
      Adventure: "Avontuur",
      "Action RPG": "Action-RPG",
      "Shoot'em up": "Shoot-'em-up",
      Sports: "Sport",
      Fighting: "Vechtspel",
      Strategy: "Strategie",
    },
    pitch: {
      Platform: "Ren, spring en zweef door handgetekende werelden vol geheimen, alleen of met een vriend op de bank.",
      Racing: "Twaalf circuits, gedeeld scherm en een rivaal die nooit remt: houd je lijn tot de laatste bocht.",
      Puzzle: "Combineer, stapel en maak het bord leeg voor het volloopt, en daag dan een vriend uit.",
      Adventure:
        "Verken een rustige wereld, praat met de mensen die er wonen en ontdek wat er gebeurd is, aanwijzing voor aanwijzing.",
      "Action RPG": "Smeed je uitrusting, leer nieuwe spreuken en vecht je in realtime een weg door kerkers.",
      "Shoot'em up": "Laveer door kogelregens, rust je schip op en versla gigantische eindbazen, credit na credit.",
      Sports: "Kies een team, leer de trucs en speel snelle potjes tegen vrienden op hetzelfde scherm.",
      Fighting: "Acht vechters met eigen moves en combo's: best of three, de winnaar houdt de controller.",
      Strategy: "Verplaats je troepen beurt voor beurt, houd de bruggen en wees een vijandelijk leger te slim af.",
    },
    madeUp: (n) => `(${n} is een verzonnen game voor de screenshots van GameUnite.)`,
  },
  pl: {
    genre: {
      Platform: "Platformówka",
      Racing: "Wyścigi",
      Puzzle: "Logiczna",
      Adventure: "Przygodowa",
      "Action RPG": "RPG akcji",
      "Shoot'em up": "Strzelanka",
      Sports: "Sportowa",
      Fighting: "Bijatyka",
      Strategy: "Strategia",
    },
    pitch: {
      Platform: "Biegaj, skacz i szybuj przez ręcznie rysowane światy pełne sekretów, sam lub z kimś na kanapie.",
      Racing: "Dwanaście tras, podzielony ekran i rywal, który nigdy nie hamuje: trzymaj linię do ostatniego zakrętu.",
      Puzzle: "Dopasowuj, układaj i czyść planszę, zanim się zapełni, a potem wyzwij znajomego na pojedynek.",
      Adventure: "Odkrywaj spokojny świat, rozmawiaj z jego mieszkańcami i dowiedz się, co się stało, trop po tropie.",
      "Action RPG": "Wykuwaj ekwipunek, ucz się nowych zaklęć i przebijaj się przez lochy w czasie rzeczywistym.",
      "Shoot'em up":
        "Lawiruj między gradem pocisków, ulepszaj statek i pokonuj gigantycznych bossów, kredyt po kredycie.",
      Sports: "Wybierz drużynę, naucz się sztuczek i graj szybkie mecze ze znajomymi na jednym ekranie.",
      Fighting:
        "Ośmiu wojowników z własnymi ciosami i combosami: do dwóch wygranych rund, zwycięzca zostaje przy padzie.",
      Strategy: "Przesuwaj wojska tura po turze, utrzymaj mosty i przechytrz wrogą armię.",
    },
    madeUp: (n) => `(${n} to wymyślona gra do zrzutów ekranu GameUnite.)`,
  },
  ru: {
    genre: {
      Platform: "Платформер",
      Racing: "Гонки",
      Puzzle: "Головоломка",
      Adventure: "Приключения",
      "Action RPG": "Экшен-RPG",
      "Shoot'em up": "Шмап",
      Sports: "Спорт",
      Fighting: "Файтинг",
      Strategy: "Стратегия",
    },
    pitch: {
      Platform: "Бегай, прыгай и парь в нарисованных от руки мирах, полных секретов, один или с другом на диване.",
      Racing:
        "Двенадцать трасс, разделённый экран и соперник, который никогда не тормозит: держи траекторию до последнего поворота.",
      Puzzle: "Сопоставляй, складывай и очищай поле, пока оно не заполнилось, а потом вызови друга на дуэль.",
      Adventure: "Исследуй тихий мир, говори с его жителями и узнай, что случилось, улика за уликой.",
      "Action RPG": "Куй снаряжение, учи новые заклинания и пробивайся через подземелья в реальном времени.",
      "Shoot'em up":
        "Уворачивайся от шквала пуль, прокачивай корабль и побеждай гигантских боссов, кредит за кредитом.",
      Sports: "Выбери команду, освой приёмы и играй быстрые матчи с друзьями на одном экране.",
      Fighting: "Восемь бойцов со своими приёмами и комбо: до двух побед, победитель остаётся с геймпадом.",
      Strategy: "Двигай войска ход за ходом, удерживай мосты и перехитри вражескую армию.",
    },
    madeUp: (n) => `(${n} — вымышленная игра для скриншотов GameUnite.)`,
  },
  uk: {
    genre: {
      Platform: "Платформер",
      Racing: "Перегони",
      Puzzle: "Головоломка",
      Adventure: "Пригоди",
      "Action RPG": "Екшн-RPG",
      "Shoot'em up": "Шмап",
      Sports: "Спорт",
      Fighting: "Файтинг",
      Strategy: "Стратегія",
    },
    pitch: {
      Platform: "Бігай, стрибай і ширяй намальованими від руки світами, повними таємниць, сам або з другом на дивані.",
      Racing:
        "Дванадцять трас, розділений екран і суперник, який ніколи не гальмує: тримай траєкторію до останнього повороту.",
      Puzzle: "Поєднуй, складай і очищай поле, доки воно не заповнилося, а потім виклич друга на дуель.",
      Adventure: "Досліджуй тихий світ, говори з його мешканцями й дізнайся, що сталося, доказ за доказом.",
      "Action RPG": "Куй спорядження, вивчай нові закляття й пробивайся крізь підземелля в реальному часі.",
      "Shoot'em up": "Ухиляйся від злив куль, прокачуй корабель і перемагай велетенських босів, кредит за кредитом.",
      Sports: "Обери команду, опануй прийоми й грай швидкі матчі з друзями на одному екрані.",
      Fighting: "Вісім бійців зі своїми прийомами й комбо: до двох перемог, переможець лишається з геймпадом.",
      Strategy: "Пересувай війська хід за ходом, утримуй мости й перехитри ворожу армію.",
    },
    madeUp: (n) => `(${n} — вигадана гра для скриншотів GameUnite.)`,
  },
  tr: {
    genre: {
      Platform: "Platform",
      Racing: "Yarış",
      Puzzle: "Bulmaca",
      Adventure: "Macera",
      "Action RPG": "Aksiyon RYO",
      "Shoot'em up": "Shoot'em up",
      Sports: "Spor",
      Fighting: "Dövüş",
      Strategy: "Strateji",
    },
    pitch: {
      Platform:
        "Sırlarla dolu, elle çizilmiş dünyalarda koş, zıpla ve süzül; tek başına ya da kanepede bir arkadaşınla.",
      Racing: "On iki pist, bölünmüş ekran ve hiç fren yapmayan bir rakip: son virajı geçene kadar çizgini koru.",
      Puzzle: "Eşleştir, diz ve tahta dolmadan temizle, sonra bir arkadaşına kafa kafaya meydan oku.",
      Adventure: "Sakin bir dünyayı keşfet, orada yaşayanlarla konuş ve olanları ipucu ipucu ortaya çıkar.",
      "Action RPG": "Teçhizatını döv, yeni büyüler öğren ve zindanlarda gerçek zamanlı olarak yolunu aç.",
      "Shoot'em up": "Mermi yağmurlarının arasından geç, gemini güçlendir ve dev bossları jeton jeton alt et.",
      Sports: "Bir takım seç, hileleri öğren ve aynı ekranda arkadaşlarınla hızlı maçlar yap.",
      Fighting: "Kendi hamleleri ve kombolarıyla sekiz dövüşçü: üç raunttan iki galibiyet, kazanan kumandayı alır.",
      Strategy: "Birliklerini tur tur ilerlet, köprüleri tut ve rakip orduyu alt et.",
    },
    madeUp: (n) => `(${n}, GameUnite ekran görüntüleri için uydurulmuş bir oyundur.)`,
  },
  ja: {
    genre: {
      Platform: "アクション",
      Racing: "レース",
      Puzzle: "パズル",
      Adventure: "アドベンチャー",
      "Action RPG": "アクションRPG",
      "Shoot'em up": "シューティング",
      Sports: "スポーツ",
      Fighting: "格闘",
      Strategy: "ストラテジー",
    },
    pitch: {
      Platform: "秘密がいっぱいの手描きの世界を、走って跳んで滑空しよう。ひとりでも、ソファで友だちとでも。",
      Racing: "12のコース、画面分割、そして絶対にブレーキを踏まないライバル。最後のコーナーまでラインを守り抜け。",
      Puzzle: "そろえて、積んで、盤面が埋まる前に消そう。そのあとは友だちと真剣勝負。",
      Adventure: "静かな世界を探索し、そこに暮らす人々と話して、何が起きたのかを手がかりひとつずつ解き明かそう。",
      "Action RPG": "装備を鍛え、新しい魔法を覚え、リアルタイムでダンジョンを切り開け。",
      "Shoot'em up": "弾幕をくぐり抜け、自機を強化し、巨大なボスを1コインずつ撃ち落とせ。",
      Sports: "チームを選び、テクニックを覚えて、同じ画面で友だちとサクッと対戦しよう。",
      Fighting: "8人のファイター、それぞれの技とコンボ。2本先取、勝った人がコントローラーを握り続ける。",
      Strategy: "ターンごとに部隊を動かし、橋を守り抜いて、敵の軍勢を出し抜け。",
    },
    madeUp: (n) => `（${n}はGameUniteのスクリーンショット用に作られた架空のゲームです。）`,
  },
  ko: {
    genre: {
      Platform: "플랫포머",
      Racing: "레이싱",
      Puzzle: "퍼즐",
      Adventure: "어드벤처",
      "Action RPG": "액션 RPG",
      "Shoot'em up": "슈팅",
      Sports: "스포츠",
      Fighting: "대전 격투",
      Strategy: "전략",
    },
    pitch: {
      Platform: "비밀로 가득한 손그림 세계를 달리고, 뛰고, 활공하세요. 혼자서도, 소파에서 친구와 함께해도 좋아요.",
      Racing: "12개의 트랙, 화면 분할, 절대 브레이크를 밟지 않는 라이벌. 마지막 코너까지 라인을 지키세요.",
      Puzzle: "맞추고, 쌓고, 판이 차기 전에 지우세요. 그다음엔 친구와 맞대결!",
      Adventure: "고요한 세계를 탐험하고, 그곳 사람들과 이야기하며 무슨 일이 있었는지 단서 하나씩 밝혀내세요.",
      "Action RPG": "장비를 단련하고 새 주문을 배우며 실시간으로 던전을 돌파하세요.",
      "Shoot'em up": "탄막을 헤치고 기체를 강화해 거대한 보스를 한 크레딧씩 쓰러뜨리세요.",
      Sports: "팀을 고르고 기술을 익혀 같은 화면에서 친구들과 빠른 경기를 즐기세요.",
      Fighting: "고유한 기술과 콤보를 가진 8명의 파이터. 3판 2선승, 이긴 사람이 컨트롤러를 지킵니다.",
      Strategy: "턴마다 부대를 움직이고 다리를 지켜 적군을 꾀로 이기세요.",
    },
    madeUp: (n) => `(${n}은(는) GameUnite 스크린숏을 위해 만든 가상의 게임입니다.)`,
  },
  zh: {
    genre: {
      Platform: "平台跳跃",
      Racing: "竞速",
      Puzzle: "益智",
      Adventure: "冒险",
      "Action RPG": "动作角色扮演",
      "Shoot'em up": "射击",
      Sports: "体育",
      Fighting: "格斗",
      Strategy: "策略",
    },
    pitch: {
      Platform: "在充满秘密的手绘世界里奔跑、跳跃、滑翔，独自一人或和朋友在沙发上一起玩。",
      Racing: "十二条赛道、分屏对战，还有一个从不踩刹车的对手：守住路线，直到最后一个弯道。",
      Puzzle: "配对、堆叠，在棋盘填满前清空它，然后和朋友一决高下。",
      Adventure: "探索一个宁静的世界，与那里的居民交谈，一条线索接一条线索地揭开真相。",
      "Action RPG": "锻造装备，学习新法术，在地下城中实时杀出一条路。",
      "Shoot'em up": "穿梭于弹幕之间，强化你的战机，一个币一个币地击败巨型首领。",
      Sports: "选一支队伍，学会技巧，在同一块屏幕上和朋友来几场快节奏比赛。",
      Fighting: "八名斗士，各有招式与连招：三局两胜，赢家继续握着手柄。",
      Strategy: "逐回合调动部队，守住桥梁，智胜敌军。",
    },
    madeUp: (n) => `（${n} 是为 GameUnite 截图虚构的游戏。）`,
  },
};

/** A made-up game's genre and description in `lang` (English when the language is unknown). */
export function gameTexts(lang: string, name: string, genre: Genre): { genre: string; desc: string } {
  const t = T[lang];
  if (!t) return { genre, desc: `${PITCH[genre]} (${name} is a made-up game for GameUnite's screenshots.)` };
  return { genre: t.genre[genre], desc: `${t.pitch[genre]} ${t.madeUp(name)}` };
}
