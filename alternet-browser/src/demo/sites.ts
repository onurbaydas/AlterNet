import type { AppView } from "../lib/api";
import type { Lang } from "../i18n";
import { landscape } from "./landscape";

export type Text = Record<Lang, string>;
const same = (text: string): Text => ({ en: text, tr: text });

export interface DemoSite {
  address: string;
  title: Text;
  description: Text;
  tags: Record<Lang, string[]>;
  version: number;
  daysAgo: number;
  blocks: number;
  bytes: number;
  contact?: string;
  passphrase?: string;
  app?: AppView;
  css: string;
  /** HTML around the page; `#page` receives the body of the current page. */
  frame: Text;
  pages: Record<string, { title: Text; body: Text }>;
  /** Runs after each page is shown, unless scripts are off. */
  script?: string;
}

// Well-formed addresses made for this demo. No sites exist there.
export const ADDRESS = {
  own: "afpgbblyao4jzixgnfapwunh2y7s6wntbrkmxjt6u7l3jlqpnl7vpmsy",
  kitchen: "agmbjjxvtqwxql266korydwmix2cwmhnboqtguw37eqns2d5jmcjm2fg",
  library: "aflm6ylocjkopnulm46nzdkn3urk6rtgjgqrxq4yalqxvnmwuzkhnf6y",
  photos: "aewfz7poltqlqsvhfthzm6tvup6vadh3oimpa4754mqrocuiwma7k5jd",
  fieldnote: "agxugotxxnurvgbi4dni35ai4pz6ahkxfwlcjsvax6cul7ujofsmpo7f",
  docs: "aefuttstcjegf3wvevb3d77ugbqe3vs7j3qaysacv5ryfiroomnodvjj",
  family: "afe6545iekdlcupjecw63yxx7tv3wg62xp6kkwcbs62b6ubwurylp6yl",
  words: "aflipogmw5xd34u2av7jamigpw446fxbo4o7vlq22j3ozxi2wrzooo5g",
  cycling: "afbdlpgpppagodlnvpyraevyp2tv5lvoxhrpfpxquwcxwnxwommyzmdj",
  weather: "afp2r377ugw6rnifzmbyekv3kqg52j6zvbft4gemhvgspa7smnbj7ejx",
  reader: "agr3kt56o7qgpstisokpgaqkqimitm5nxup2dlzr27io7lffjrceve3p",
} as const;

const link = (key: keyof typeof ADDRESS, text: string, path = "") => `<a href="alter://${ADDRESS[key]}${path}">${text}</a>`;

// ─── Kitchen notebook ───────────────────────────────────────────────────────

const SOUP = `<svg viewBox="0 0 640 400" preserveAspectRatio="xMidYMid slice" role="img"><rect width="640" height="400" fill="#c9553a"/><path d="M0 400V250l640-60v210z" fill="#a83f2a"/><ellipse cx="330" cy="236" rx="196" ry="146" fill="#7a2a1b" opacity=".45"/><circle cx="320" cy="205" r="164" fill="#f6eee0"/><circle cx="320" cy="205" r="146" fill="#e6d8c0"/><circle cx="320" cy="205" r="134" fill="#e2952f"/><path d="M232 165c44-46 128-52 172-14-30 4-44 26-82 24-36-2-58-14-90-10z" fill="#eeb04f"/><path d="M250 236c30 26 74 6 98 22s42 14 62-8c-8 50-58 72-98 66-34-4-58-34-62-80z" fill="#d07f20"/><g fill="#a8331d"><circle cx="286" cy="196" r="5"/><circle cx="306" cy="214" r="4"/><circle cx="348" cy="190" r="5"/><circle cx="366" cy="222" r="4"/><circle cx="330" cy="242" r="5"/><circle cx="278" cy="232" r="3"/></g><g fill="#4f7a3a"><path d="M330 176c14-14 32-10 36-6-6 12-22 16-36 6z"/><path d="M296 246c-16-2-22-16-22-22 14 0 22 8 22 22z"/><path d="M370 250c10-12 24-12 28-8-4 10-16 14-28 8z"/></g><g transform="rotate(24 560 200)"><rect x="548" y="150" width="20" height="230" rx="10" fill="#e9e3d8"/><ellipse cx="558" cy="110" rx="32" ry="52" fill="#e9e3d8"/><ellipse cx="558" cy="112" rx="23" ry="41" fill="#cfc7b8"/></g><path d="M48 60c44-34 98-20 108 14-36 40-94 26-108-14z" fill="#f0c94a"/><path d="M64 60c32-22 66-14 78 10-28 22-64 16-78-10z" fill="#f7e08a"/></svg>`;

const kitchen: DemoSite = {
  address: ADDRESS.kitchen,
  title: { en: "Kitchen Notebook", tr: "Mutfak Defteri" },
  description: {
    en: "Everyday recipes with few ingredients, cooked and corrected many times.",
    tr: "Az malzemeli, defalarca pişirilip düzeltilmiş gündelik tarifler.",
  },
  tags: { en: ["recipes", "cooking", "vegetarian"], tr: ["tarifler", "yemek", "vejetaryen"] },
  version: 23,
  daysAgo: 4,
  blocks: 61,
  bytes: 14_800_000,
  contact: "alterchat://connect?peer=12D3KooWQ7sHk5pYw3nJd8xTfVb2mRz9cLgE4uAaN6tKyXhPqDkW",
  css: `
body{background:#fbf6ec;color:#2f2520;font:17px/1.65 Georgia,"Noto Serif","DejaVu Serif",serif}
header{display:flex;flex-wrap:wrap;gap:8px 28px;align-items:baseline;padding:22px 5vw;border-bottom:1px solid #e3d6c0}
header strong{font-size:21px}nav{display:flex;gap:22px}a{color:#9a3418;text-underline-offset:3px}
nav a{color:#5d4d43;text-decoration:none}nav a[aria-current]{color:#9a3418;text-decoration:underline}
main{max-width:920px;margin:0 auto;padding:34px 5vw 70px}h1{font-size:clamp(28px,4.4vw,42px);line-height:1.12;margin:0 0 10px;letter-spacing:-.01em}
.lead{font-size:19px;color:#5d4d43;max-width:56ch;margin:0 0 26px}.pic svg{border-radius:6px;width:100%;height:clamp(180px,38vw,330px);object-fit:cover}
.cols{display:grid;grid-template-columns:repeat(auto-fit,minmax(230px,1fr));gap:36px;margin-top:30px}.cols>:last-child{grid-column:span 1}
h2{font-size:22px;margin:0 0 10px}ul,ol{margin:0;padding-left:20px}li{margin:6px 0}
.count{display:flex;align-items:center;gap:10px;margin:0 0 12px;font-size:15px}button{width:30px;height:30px;border:1px solid #9a3418;border-radius:50%;background:none;color:#9a3418;font-size:18px;line-height:1;cursor:pointer}
.list{list-style:none;padding:0;border-top:1px solid #e3d6c0}.list li{margin:0;padding:16px 0;border-bottom:1px solid #e3d6c0}.list a{font-size:21px}.list span{display:block;color:#5d4d43}`,
  frame: {
    en: `<header><strong>Kitchen Notebook</strong><nav><a href="/">Recipes</a><a href="/lentil-soup">Lentil soup</a><a href="/about">About</a></nav></header><main id="page"></main>`,
    tr: `<header><strong>Mutfak Defteri</strong><nav><a href="/">Tarifler</a><a href="/lentil-soup">Mercimek çorbası</a><a href="/about">Hakkında</a></nav></header><main id="page"></main>`,
  },
  pages: {
    "/": {
      title: { en: "Recipes", tr: "Tarifler" },
      body: {
        en: `<h1>What I cook on weekdays</h1><p class="lead">Each recipe fits on one page and uses one pot or one tray where possible.</p><ul class="list"><li><a href="/lentil-soup">Red lentil soup</a><span>35 minutes, one pot. With mint butter and lemon.</span></li><li><a href="/flatbread">Pan flatbread</a><span>25 minutes and 30 minutes of rest. Flour, yoghurt, salt.</span></li><li><a href="/aubergines">Baked aubergines</a><span>55 minutes, one tray. Tomatoes, garlic, plenty of oil.</span></li></ul>`,
        tr: `<h1>Hafta içi ne pişiriyorum</h1><p class="lead">Her tarif bir sayfaya sığar ve mümkünse tek tencere ya da tek tepsi ister.</p><ul class="list"><li><a href="/lentil-soup">Kırmızı mercimek çorbası</a><span>35 dakika, tek tencere. Naneli tereyağı ve limonla.</span></li><li><a href="/flatbread">Tavada ekmek</a><span>25 dakika ve 30 dakika dinlenme. Un, yoğurt, tuz.</span></li><li><a href="/aubergines">Fırında patlıcan</a><span>55 dakika, tek tepsi. Domates, sarımsak, bol yağ.</span></li></ul>`,
      },
    },
    "/lentil-soup": {
      title: { en: "Red lentil soup", tr: "Kırmızı mercimek çorbası" },
      body: {
        en: `<h1>Red lentil soup</h1><p class="lead">Thick, quick and better on the second day. The potato makes it creamy without cream.</p><div class="pic">${SOUP}</div><div class="cols"><section><h2>Ingredients</h2><p class="count" hidden><button data-step="-1" aria-label="Fewer servings">−</button><span><b id="n">4</b> servings</span><button data-step="1" aria-label="More servings">+</button></p><ul><li><span data-q="250">250</span> g red lentils</li><li><span data-q="1">1</span> large onion</li><li><span data-q="1">1</span> potato</li><li><span data-q="2">2</span> tbsp tomato paste</li><li><span data-q="1.2">1.2</span> l water</li><li><span data-q="40">40</span> g butter, dried mint</li></ul></section><section><h2>Method</h2><ol><li>Soften the chopped onion in a little oil for eight minutes.</li><li>Stir in the tomato paste and let it darken.</li><li>Add lentils, diced potato and water. Simmer for 25 minutes.</li><li>Blend, then season with salt.</li><li>Melt the butter with the mint and pour it over the bowls. Serve with ${link("kitchen", "flatbread", "/flatbread")} and lemon.</li></ol></section></div>`,
        tr: `<h1>Kırmızı mercimek çorbası</h1><p class="lead">Koyu, çabuk ve ertesi gün daha güzel. Patates, krema olmadan kıvam verir.</p><div class="pic">${SOUP}</div><div class="cols"><section><h2>Malzemeler</h2><p class="count" hidden><button data-step="-1" aria-label="Daha az kişi">−</button><span><b id="n">4</b> kişilik</span><button data-step="1" aria-label="Daha çok kişi">+</button></p><ul><li><span data-q="250">250</span> g kırmızı mercimek</li><li><span data-q="1">1</span> büyük soğan</li><li><span data-q="1">1</span> patates</li><li><span data-q="2">2</span> yemek kaşığı salça</li><li><span data-q="1.2">1,2</span> l su</li><li><span data-q="40">40</span> g tereyağı, kuru nane</li></ul></section><section><h2>Yapılışı</h2><ol><li>Doğranmış soğanı az yağda sekiz dakika kavurun.</li><li>Salçayı ekleyin, rengi koyulaşana kadar karıştırın.</li><li>Mercimeği, küp patatesi ve suyu koyup 25 dakika pişirin.</li><li>Blenderdan geçirin, tuzunu ayarlayın.</li><li>Tereyağını naneyle eritip kâselere gezdirin. ${link("kitchen", "Tava ekmeği", "/flatbread")} ve limonla servis edin.</li></ol></section></div>`,
      },
    },
    "/flatbread": {
      title: { en: "Pan flatbread", tr: "Tavada ekmek" },
      body: {
        en: `<h1>Pan flatbread</h1><p class="lead">No yeast. Yoghurt keeps the dough soft.</p><div class="cols"><section><h2>Ingredients</h2><ul><li>300 g flour</li><li>200 g yoghurt</li><li>1 tsp salt</li><li>1 tsp baking powder</li></ul></section><section><h2>Method</h2><ol><li>Knead everything for five minutes and rest for 30.</li><li>Roll out six rounds.</li><li>Bake in a dry, very hot pan, two minutes on each side.</li></ol></section></div>`,
        tr: `<h1>Tavada ekmek</h1><p class="lead">Maya yok. Yoğurt hamuru yumuşak tutar.</p><div class="cols"><section><h2>Malzemeler</h2><ul><li>300 g un</li><li>200 g yoğurt</li><li>1 tatlı kaşığı tuz</li><li>1 tatlı kaşığı kabartma tozu</li></ul></section><section><h2>Yapılışı</h2><ol><li>Hepsini beş dakika yoğurup 30 dakika dinlendirin.</li><li>Altı yuvarlak açın.</li><li>Kuru ve çok sıcak tavada her yüzünü iki dakika pişirin.</li></ol></section></div>`,
      },
    },
    "/aubergines": {
      title: { en: "Baked aubergines", tr: "Fırında patlıcan" },
      body: {
        en: `<h1>Baked aubergines</h1><p class="lead">The oven does the work.</p><ol><li>Halve four aubergines, score and salt them.</li><li>Rub with six tablespoons of oil and bake cut side down at 220 °C for 30 minutes.</li><li>Turn, cover with grated tomato and garlic, bake for 20 more minutes.</li></ol>`,
        tr: `<h1>Fırında patlıcan</h1><p class="lead">İşi fırın yapar.</p><ol><li>Dört patlıcanı ikiye bölüp çizin ve tuzlayın.</li><li>Altı kaşık yağla ovun, kesik yüzü altta 220 °C'de 30 dakika pişirin.</li><li>Çevirin, rendelenmiş domates ve sarımsağı yayıp 20 dakika daha pişirin.</li></ol>`,
      },
    },
    "/about": {
      title: { en: "About", tr: "Hakkında" },
      body: {
        en: `<h1>About this notebook</h1><p>I write down what I cook and change the page when a recipe gets better. For books about food I use the ${link("library", "Riverside Library")}. Measurements follow the <a href="https://www.bipm.org/en/measurement-units">SI units</a>.</p>`,
        tr: `<h1>Bu defter hakkında</h1><p>Pişirdiklerimi yazıyor, tarif iyileştikçe sayfayı değiştiriyorum. Yemek kitapları için ${link("library", "Dereboyu Kütüphanesi")}'ne gidiyorum. Ölçüler <a href="https://www.bipm.org/en/measurement-units">SI birimleriyle</a> yazılmıştır.</p>`,
      },
    },
  },
  script: `
const count = document.querySelector(".count");
if (count) {
  count.hidden = false;
  let n = 4;
  for (const b of count.querySelectorAll("button")) b.onclick = () => {
    n = Math.min(12, Math.max(1, n + Number(b.dataset.step)));
    document.getElementById("n").textContent = n;
    for (const q of document.querySelectorAll("[data-q]")) q.textContent = (Math.round(q.dataset.q * n / 4 * 10) / 10).toLocaleString(document.documentElement.lang);
  };
}`,
};

// ─── Library ────────────────────────────────────────────────────────────────

const library: DemoSite = {
  address: ADDRESS.library,
  title: { en: "Riverside Library", tr: "Dereboyu Kütüphanesi" },
  description: {
    en: "Opening hours, events and new books of the town library.",
    tr: "Kasaba kütüphanesinin çalışma saatleri, etkinlikleri ve yeni kitapları.",
  },
  tags: { en: ["library", "books", "events"], tr: ["kütüphane", "kitap", "etkinlik"] },
  version: 118,
  daysAgo: 1,
  blocks: 34,
  bytes: 6_100_000,
  css: `
body{background:#fff;color:#10243d;font:16px/1.6 system-ui,sans-serif}
header{background:#10243d;color:#fff;padding:26px 6vw 0}header strong{font-size:24px}nav{display:flex;gap:4px;margin-top:18px}
nav a{padding:9px 16px;color:#c9d8ec;text-decoration:none;border-radius:4px 4px 0 0}nav a[aria-current]{background:#fff;color:#10243d}
main{max-width:860px;padding:34px 6vw 70px}h1{font-size:30px;line-height:1.2;margin:0 0 14px}a{color:#1b57a8}
table{border-collapse:collapse;width:100%;margin:18px 0}td,th{padding:10px 14px 10px 0;border-bottom:1px solid #d5deea;text-align:left}th{color:#4c6079;font-size:14px}
.now{display:inline-block;padding:4px 12px;background:#e2f0df;color:#1d5130;border-radius:4px}`,
  frame: {
    en: `<header><strong>Riverside Library</strong><nav><a href="/">Hours</a><a href="/events">Events</a><a href="/new-books">New books</a></nav></header><main id="page"></main>`,
    tr: `<header><strong>Dereboyu Kütüphanesi</strong><nav><a href="/">Saatler</a><a href="/events">Etkinlikler</a><a href="/new-books">Yeni kitaplar</a></nav></header><main id="page"></main>`,
  },
  pages: {
    "/": {
      title: { en: "Hours", tr: "Çalışma saatleri" },
      body: {
        en: `<h1>Opening hours</h1><p class="now">The reading room is open to everyone, no card needed</p><table><tr><th>Day</th><th>Lending</th><th>Reading room</th></tr><tr><td>Monday</td><td>closed</td><td>closed</td></tr><tr><td>Tuesday to Friday</td><td>10:00 to 18:00</td><td>9:00 to 20:00</td></tr><tr><td>Saturday</td><td>10:00 to 14:00</td><td>10:00 to 16:00</td></tr></table><p>Mill Lane 4, next to the old bridge.</p>`,
        tr: `<h1>Çalışma saatleri</h1><p class="now">Okuma salonu herkese açık, kart gerekmez</p><table><tr><th>Gün</th><th>Ödünç verme</th><th>Okuma salonu</th></tr><tr><td>Pazartesi</td><td>kapalı</td><td>kapalı</td></tr><tr><td>Salıdan cumaya</td><td>10.00–18.00</td><td>9.00–20.00</td></tr><tr><td>Cumartesi</td><td>10.00–14.00</td><td>10.00–16.00</td></tr></table><p>Değirmen Sokağı 4, eski köprünün yanı.</p>`,
      },
    },
    "/events": {
      title: { en: "Events", tr: "Etkinlikler" },
      body: {
        en: `<h1>Events</h1><table><tr><th>When</th><th>What</th></tr><tr><td>Thursday, 17:00</td><td>Repairing worn book spines, workshop for eight people</td></tr><tr><td>Saturday, 11:00</td><td>Story hour for children from four years</td></tr><tr><td>Next Tuesday, 19:00</td><td>Evening with the photographer of ${link("photos", "Morning Walks")}</td></tr></table>`,
        tr: `<h1>Etkinlikler</h1><table><tr><th>Ne zaman</th><th>Ne</th></tr><tr><td>Perşembe, 17.00</td><td>Yıpranmış kitap sırtlarını onarma, sekiz kişilik atölye</td></tr><tr><td>Cumartesi, 11.00</td><td>Dört yaş ve üstü çocuklar için masal saati</td></tr><tr><td>Gelecek salı, 19.00</td><td>${link("photos", "Sabah Yürüyüşleri")} fotoğrafçısıyla söyleşi</td></tr></table>`,
      },
    },
    "/new-books": {
      title: { en: "New books", tr: "Yeni kitaplar" },
      body: {
        en: `<h1>New on the shelves</h1><table><tr><th>Shelf</th><th>Subject</th><th>Copies</th></tr><tr><td>630</td><td>Growing vegetables on balconies</td><td>2</td></tr><tr><td>641</td><td>Bread from old grain varieties</td><td>1</td></tr><tr><td>796</td><td>Cycling maps of the valley</td><td>3</td></tr></table>`,
        tr: `<h1>Raflara yeni gelenler</h1><table><tr><th>Raf</th><th>Konu</th><th>Adet</th></tr><tr><td>630</td><td>Balkonda sebze yetiştirmek</td><td>2</td></tr><tr><td>641</td><td>Eski tahıllardan ekmek</td><td>1</td></tr><tr><td>796</td><td>Vadinin bisiklet haritaları</td><td>3</td></tr></table>`,
      },
    },
  },
};

// ─── Photo journal ──────────────────────────────────────────────────────────

const LAKE = landscape({ seed: 41, sky: ["#31486e", "#e29a78", "#f6d6a4"], hills: ["#b98a86", "#23304a"], sun: { x: 760, y: 330, r: 34, color: "#fff0c9" }, water: true });
const FOG = landscape({ seed: 97, sky: ["#8fa9b4", "#c9d5d3", "#eceee6"], hills: ["#c3d0cd", "#2c4a48"] });
const RIDGE = landscape({ seed: 12, sky: ["#1c2448", "#6b4a78", "#e98b62"], hills: ["#a9606e", "#141a30"], sun: { x: 330, y: 380, r: 26, color: "#ffd9a0" } });

const photos: DemoSite = {
  address: ADDRESS.photos,
  title: { en: "Morning Walks", tr: "Sabah Yürüyüşleri" },
  description: {
    en: "A photo journal. The same valley, usually before seven o'clock.",
    tr: "Bir fotoğraf günlüğü. Hep aynı vadi, çoğu zaman saat yediden önce.",
  },
  tags: { en: ["photography", "nature", "journal"], tr: ["fotoğraf", "doğa", "günlük"] },
  version: 46,
  daysAgo: 9,
  blocks: 412,
  bytes: 188_000_000,
  contact: "alterchat://connect?peer=12D3KooWKf2vRxP8dNq6mTzYc4LhJ7sGbWu5aE3nXtQkVy9DpHrM",
  css: `
body{background:#151617;color:#dcdad4;font:16px/1.6 system-ui,sans-serif}header{display:flex;justify-content:space-between;gap:20px;padding:22px 4vw}
a{color:#e8b48c}nav{display:flex;gap:20px}nav a{color:#a5a39c;text-decoration:none}nav a[aria-current]{color:#fff}
figure{margin:0 0 44px}figure svg{width:100%;height:auto}figcaption{padding:12px 4vw;color:#a5a39c}figcaption b{color:#dcdad4;font-weight:600}.text{max-width:60ch;padding:10vh 4vw}`,
  frame: {
    en: `<header><strong>Morning Walks</strong><nav><a href="/">Pictures</a><a href="/notes">Notes</a></nav></header><main id="page"></main>`,
    tr: `<header><strong>Sabah Yürüyüşleri</strong><nav><a href="/">Resimler</a><a href="/notes">Notlar</a></nav></header><main id="page"></main>`,
  },
  pages: {
    "/": {
      title: { en: "Pictures", tr: "Resimler" },
      body: {
        en: `<figure>${LAKE}<figcaption><b>Reservoir, 6:12.</b> No wind for the first time this month.</figcaption></figure><figure>${FOG}<figcaption><b>Above the quarry, 6:40.</b> The fog stayed until nine.</figcaption></figure><figure>${RIDGE}<figcaption><b>East ridge, 5:55.</b> Four minutes before sunrise.</figcaption></figure>`,
        tr: `<figure>${LAKE}<figcaption><b>Baraj gölü, 6.12.</b> Bu ay ilk kez rüzgâr yok.</figcaption></figure><figure>${FOG}<figcaption><b>Taş ocağının üstü, 6.40.</b> Sis dokuza kadar kalkmadı.</figcaption></figure><figure>${RIDGE}<figcaption><b>Doğu sırtı, 5.55.</b> Gün doğumuna dört dakika kala.</figcaption></figure>`,
      },
    },
    "/notes": {
      title: { en: "Notes", tr: "Notlar" },
      body: {
        en: `<div class="text"><p>I walk the same nine kilometres and carry one lens. The weather comes from the ${link("weather", "Hilltop weather station")}.</p></div>`,
        tr: `<div class="text"><p>Hep aynı dokuz kilometreyi yürüyor, yanıma tek objektif alıyorum. Hava bilgisini ${link("weather", "Tepe hava istasyonu")} sitesinden izliyorum.</p></div>`,
      },
    },
  },
};

// ─── Open source project ────────────────────────────────────────────────────

const DOCS_CSS = `
body{background:#fdfdfc;color:#22252b;font:15.5px/1.65 system-ui,sans-serif;display:grid;grid-template-columns:210px minmax(0,1fr);min-height:100vh}
header{padding:28px 22px;border-right:1px solid #e4e4df;background:#f6f6f2}header strong{font-size:18px}nav{display:grid;gap:4px;margin-top:20px}
nav a{padding:5px 10px;margin:0 -10px;border-radius:5px;color:#4c515c;text-decoration:none}nav a[aria-current]{background:#e4e7dc;color:#22252b;font-weight:600}
main{padding:34px 5vw 70px;max-width:820px}h1{font-size:30px;margin:0 0 12px;line-height:1.2}h2{font-size:20px;margin:30px 0 8px}a{color:#3d6b1f}
pre{padding:14px 16px;background:#22252b;color:#e8eadf;border-radius:6px;overflow:auto;font-size:13.5px}code{font-family:ui-monospace,"DejaVu Sans Mono",monospace;font-size:.92em}
@media(max-width:620px){body{display:block}header{border:0}}`;

const docs: DemoSite = {
  address: ADDRESS.docs,
  title: same("Fieldnote documentation"),
  description: same("Manual for Fieldnote, a command line notebook that stores plain text files."),
  tags: { en: ["documentation", "software", "opensource"], tr: ["belge", "yazılım", "opensource"] },
  version: 71,
  daysAgo: 12,
  blocks: 96,
  bytes: 9_400_000,
  css: DOCS_CSS,
  frame: same(`<header><strong>Fieldnote 3.2</strong><nav><a href="/">Overview</a><a href="/install">Install</a><a href="/search">Search notes</a></nav></header><main id="page"></main>`),
  pages: {
    "/": {
      title: same("Overview"),
      body: same(`<h1>Overview</h1><p>Fieldnote keeps notes as text files in one folder. It adds dates, tags and a fast search, and it leaves the files readable without Fieldnote.</p><pre>$ fieldnote add "Checked pump 3, seal is worn" --tag repair
Saved 2026-05-04.txt, line 12</pre><h2>Next steps</h2><p><a href="/install">Install Fieldnote</a>, then read how to <a href="/search">search notes</a>. The project page is ${link("fieldnote", "here")}.</p>`),
    },
    "/install": {
      title: same("Install"),
      body: same(`<h1>Install</h1><p>Every release is published on this site together with its checksum.</p><pre>$ tar xf fieldnote-3.2.tar.gz
$ cd fieldnote-3.2
$ make install</pre><h2>Requirements</h2><p>A C compiler and make. There are no other dependencies. Source code: <a href="https://example.org/fieldnote">example.org/fieldnote</a>.</p>`),
    },
    "/search": {
      title: same("Search notes"),
      body: same(`<h1>Search notes</h1><p>Words are combined with "and". A tag starts with a plus sign.</p><pre>$ fieldnote find pump +repair --since 2026-01
2026-05-04  Checked pump 3, seal is worn
2026-02-11  Pump 3 loses pressure overnight</pre>`),
    },
  },
};

const fieldnote: DemoSite = {
  address: ADDRESS.fieldnote,
  title: same("Fieldnote"),
  description: same("Project page of the command line notebook Fieldnote."),
  tags: { en: ["software", "opensource"], tr: ["yazılım", "opensource"] },
  version: 15,
  daysAgo: 12,
  blocks: 8,
  bytes: 700_000,
  css: DOCS_CSS,
  frame: same(`<header><strong>Fieldnote</strong><nav><a href="/">News</a></nav></header><main id="page"></main>`),
  pages: {
    "/": {
      title: same("News"),
      body: same(`<h1>Version 3.2</h1><p>Search is twice as fast on folders with more than ten thousand notes, and dates can be written in ISO format everywhere. Read the ${link("docs", "documentation")}.</p>`),
    },
  },
};

// ─── Encrypted family site ──────────────────────────────────────────────────

const family: DemoSite = {
  address: ADDRESS.family,
  title: { en: "Harbour House", tr: "Liman Evi" },
  description: {
    en: "Dates and pictures for the family. The passphrase in this demo is: demo",
    tr: "Aile için tarihler ve resimler. Bu demodaki parola: demo",
  },
  tags: { en: ["family"], tr: ["aile"] },
  version: 9,
  daysAgo: 20,
  blocks: 57,
  bytes: 41_000_000,
  passphrase: "demo",
  css: `body{background:#eef3f6;color:#1e2f3b;font:17px/1.6 system-ui,sans-serif}main{max-width:720px;margin:0 auto;padding:40px 5vw}h1{font-size:32px;margin:0 0 8px}figure{margin:0 0 28px}figure svg{border-radius:8px}dt{font-weight:650;margin-top:16px}dd{margin:0}`,
  frame: same(`<main id="page"></main>`),
  pages: {
    "/": {
      title: { en: "Summer plan", tr: "Yaz planı" },
      body: {
        en: `<figure>${LAKE}</figure><h1>Summer plan</h1><dl><dt>1 to 14 July</dt><dd>Grandparents and the twins. Please water the figs.</dd><dt>15 to 31 July</dt><dd>Free, write to the group if you want the house.</dd><dt>August</dt><dd>Everybody, the boat is booked for the 9th.</dd></dl>`,
        tr: `<figure>${LAKE}</figure><h1>Yaz planı</h1><dl><dt>1–14 Temmuz</dt><dd>Büyükanne, büyükbaba ve ikizler. İncirleri sulamayı unutmayın.</dd><dt>15–31 Temmuz</dt><dd>Boş, evi isteyen gruba yazsın.</dd><dt>Ağustos</dt><dd>Herkes, tekne ayın 9'u için ayrıldı.</dd></dl>`,
      },
    },
  },
};

// ─── App ────────────────────────────────────────────────────────────────────

const words: DemoSite = {
  address: ADDRESS.words,
  title: { en: "Word Count", tr: "Sözcük Sayacı" },
  description: {
    en: "Counts words, sentences and the time needed to read a text.",
    tr: "Bir metnin sözcüklerini, cümlelerini ve okuma süresini hesaplar.",
  },
  tags: { en: ["app", "writing", "tools"], tr: ["uygulama", "yazı", "araçlar"] },
  version: 6,
  daysAgo: 33,
  blocks: 5,
  bytes: 210_000,
  app: {
    name: "Word Count",
    version: "1.3.0",
    description: "",
    capabilities: ["storage", "clock"],
    granted: [],
  },
  css: `body{background:#f4f1fa;color:#262036;font:16.5px/1.65 system-ui,sans-serif}main{max-width:640px;margin:0 auto;padding:44px 6vw}h1{font-size:34px;line-height:1.15;margin:0 0 12px}h2{font-size:19px;margin:30px 0 6px}code{font-family:ui-monospace,"DejaVu Sans Mono",monospace}.bars{display:grid;gap:8px;margin:26px 0;font-size:14.5px}.bars div{display:grid;grid-template-columns:110px 1fr;align-items:center;gap:12px}.bars i{display:block;height:16px;background:#6a51a3;border-radius:3px}`,
  frame: same(`<main id="page"></main>`),
  pages: {
    "/": {
      title: { en: "Word Count", tr: "Sözcük Sayacı" },
      body: {
        en: `<h1>Word Count</h1><p>Paste a text into the app panel and run it. The app answers with the number of words and sentences, the reading time and the most frequent words.</p><div class="bars"><div>Short note<i style="width:12%"></i></div><div>Letter<i style="width:34%"></i></div><div>Short story<i style="width:88%"></i></div></div><h2>Permissions</h2><p><b>Keep data</b> remembers the last count, so the app can show the difference. <b>Read the time</b> writes the date next to it. The app also works without both.</p><h2>Source</h2><p>The program is <code>app.wasm</code>, 41 KB. Its source is part of this site.</p>`,
        tr: `<h1>Sözcük Sayacı</h1><p>Metni uygulama paneline yapıştırıp çalıştırın. Uygulama sözcük ve cümle sayısını, okuma süresini ve en sık geçen sözcükleri verir.</p><div class="bars"><div>Kısa not<i style="width:12%"></i></div><div>Mektup<i style="width:34%"></i></div><div>Kısa öykü<i style="width:88%"></i></div></div><h2>İzinler</h2><p><b>Veri saklama</b> son sayımı hatırlar, böylece fark gösterilebilir. <b>Saati okuma</b> yanına tarihi yazar. Uygulama ikisi olmadan da çalışır.</p><h2>Kaynak</h2><p>Program <code>app.wasm</code> dosyasıdır, 41 KB. Kaynağı bu sitenin içindedir.</p>`,
      },
    },
  },
};

// ─── Sites found through tags and names ─────────────────────────────────────

const PLAIN = `body{background:#fff;color:#1f2a24;font:16.5px/1.65 system-ui,sans-serif}main{max-width:680px;margin:0 auto;padding:44px 6vw}h1{font-size:32px;line-height:1.2;margin:0 0 12px}table{border-collapse:collapse;width:100%;margin:20px 0}td,th{padding:9px 12px 9px 0;border-bottom:1px solid #d9e2dc;text-align:left}a{color:#1f6b46}`;

const cycling: DemoSite = {
  address: ADDRESS.cycling,
  title: { en: "Valley Cycling Club", tr: "Vadi Bisiklet Kulübü" },
  description: {
    en: "Sunday rides, route descriptions and a tool library for members.",
    tr: "Pazar turları, güzergâh tarifleri ve üyeler için alet kitaplığı.",
  },
  tags: { en: ["cycling", "nature", "events"], tr: ["bisiklet", "doğa", "etkinlik"] },
  version: 31,
  daysAgo: 6,
  blocks: 40,
  bytes: 11_000_000,
  css: PLAIN,
  frame: same(`<main id="page"></main>`),
  pages: {
    "/": {
      title: { en: "Sunday rides", tr: "Pazar turları" },
      body: {
        en: `<h1>Sunday rides</h1><p>We start at 8:30 at the old bridge. Nobody is left behind.</p><table><tr><th>Route</th><th>Distance</th><th>Climb</th></tr><tr><td>Reservoir loop</td><td>42 km</td><td>380 m</td></tr><tr><td>Quarry and back</td><td>28 km</td><td>510 m</td></tr><tr><td>East ridge</td><td>63 km</td><td>1120 m</td></tr></table>`,
        tr: `<h1>Pazar turları</h1><p>8.30'da eski köprüden başlıyoruz. Kimse geride bırakılmaz.</p><table><tr><th>Güzergâh</th><th>Uzunluk</th><th>Tırmanış</th></tr><tr><td>Baraj gölü turu</td><td>42 km</td><td>380 m</td></tr><tr><td>Taş ocağı gidiş dönüş</td><td>28 km</td><td>510 m</td></tr><tr><td>Doğu sırtı</td><td>63 km</td><td>1120 m</td></tr></table>`,
      },
    },
  },
};

const weather: DemoSite = {
  address: ADDRESS.weather,
  title: { en: "Hilltop Weather Station", tr: "Tepe Hava İstasyonu" },
  description: {
    en: "Temperature, rain and wind, measured on a barn roof since 2011.",
    tr: "2011'den beri bir ahır çatısında ölçülen sıcaklık, yağış ve rüzgâr.",
  },
  tags: { en: ["weather", "nature", "data"], tr: ["hava", "doğa", "veri"] },
  version: 2204,
  daysAgo: 0,
  blocks: 19,
  bytes: 3_300_000,
  css: PLAIN,
  frame: same(`<main id="page"></main>`),
  pages: {
    "/": {
      title: { en: "This week", tr: "Bu hafta" },
      body: {
        en: `<h1>This week</h1><table><tr><th>Day</th><th>Low</th><th>High</th><th>Rain</th></tr><tr><td>Monday</td><td>9 °C</td><td>21 °C</td><td>0 mm</td></tr><tr><td>Tuesday</td><td>11 °C</td><td>18 °C</td><td>6 mm</td></tr><tr><td>Wednesday</td><td>8 °C</td><td>19 °C</td><td>1 mm</td></tr></table>`,
        tr: `<h1>Bu hafta</h1><table><tr><th>Gün</th><th>En düşük</th><th>En yüksek</th><th>Yağış</th></tr><tr><td>Pazartesi</td><td>9 °C</td><td>21 °C</td><td>0 mm</td></tr><tr><td>Salı</td><td>11 °C</td><td>18 °C</td><td>6 mm</td></tr><tr><td>Çarşamba</td><td>8 °C</td><td>19 °C</td><td>1 mm</td></tr></table>`,
      },
    },
  },
};

const own: DemoSite = {
  address: ADDRESS.own,
  title: { en: "Workshop Notes", tr: "Atölye Notları" },
  description: { en: "Repairing old furniture, step by step.", tr: "Eski mobilyaları adım adım onarmak." },
  tags: { en: ["woodworking", "repair"], tr: ["ahşap", "onarım"] },
  version: 12,
  daysAgo: 3,
  blocks: 28,
  bytes: 7_900_000,
  css: PLAIN,
  frame: same(`<main id="page"></main>`),
  pages: {
    "/": {
      title: { en: "Chair with a loose leg", tr: "Ayağı oynayan sandalye" },
      body: {
        en: `<h1>Chair with a loose leg</h1><ol><li>Pull the joint apart and scrape off the old glue.</li><li>Test the fit dry. A gap up to half a millimetre is fine.</li><li>Glue, clamp and leave it for a day.</li></ol><p>Books about joints are at the ${link("library", "Riverside Library")}.</p>`,
        tr: `<h1>Ayağı oynayan sandalye</h1><ol><li>Birleşimi ayırın, eski tutkalı kazıyın.</li><li>Tutkalsız deneyin. Yarım milimetreye kadar boşluk sorun değildir.</li><li>Tutkallayın, işkenceyle sıkın ve bir gün bekletin.</li></ol><p>Birleşimlerle ilgili kitaplar ${link("library", "Dereboyu Kütüphanesi")}'nde var.</p>`,
      },
    },
  },
};

export const SITES: readonly DemoSite[] = [own, kitchen, library, photos, docs, fieldnote, family, words, cycling, weather];
