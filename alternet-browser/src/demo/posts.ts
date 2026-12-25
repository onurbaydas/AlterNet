import { ADDRESS, type Text } from "./sites";

export interface DemoPost {
  id: string;
  parent: string | null;
  author: string;
  title: Text | null;
  body: Text;
  hoursAgo: number;
}

const same = (text: string): Text => ({ en: text, tr: text });

/** Board names are the same for everyone, so they are not translated. */
export const BOARDS: Record<string, DemoPost[]> = {
  gardening: [
    { id: "g1", parent: null, author: ADDRESS.cycling, title: { en: "Tomatoes on a north balcony?", tr: "Kuzey balkonunda domates olur mu?" }, body: { en: "I get about four hours of sun in June. Has anyone managed tomatoes with that, or should I stay with salad and herbs?", tr: "Haziranda dört saat kadar güneş alıyorum. Bu kadarıyla domates yetiştiren oldu mu, yoksa salata ve otlarla mı devam edeyim?" }, hoursAgo: 52 },
    { id: "g2", parent: "g1", author: ADDRESS.kitchen, title: null, body: { en: "Cherry tomatoes, yes. The large ones stayed green until October. Use a dark pot, it warms up faster.", tr: "Çeri domates olur. Büyükleri ekime kadar yeşil kaldı. Koyu renk saksı kullan, daha çabuk ısınıyor." }, hoursAgo: 49 },
    { id: "g3", parent: "g2", author: ADDRESS.weather, title: null, body: { en: `Nights matter too. Below 12 °C they stop growing. I publish the lows for the valley every day: alter://${ADDRESS.weather}`, tr: `Geceler de önemli. 12 °C altında büyüme durur. Vadinin en düşük sıcaklıklarını her gün yayınlıyorum: alter://${ADDRESS.weather}` }, hoursAgo: 30 },
    { id: "g4", parent: "g1", author: ADDRESS.own, title: null, body: { en: "A white board behind the plants helped me. It reflects a surprising amount of light.", tr: "Bitkilerin arkasına koyduğum beyaz levha işe yaradı. Şaşırtıcı derecede ışık yansıtıyor." }, hoursAgo: 5 },
    { id: "g5", parent: null, author: ADDRESS.library, title: { en: "Seed swap on Saturday", tr: "Cumartesi tohum takası" }, body: { en: "From 11:00 in the reading room. Please label bags with variety and year.", tr: "11.00'den itibaren okuma salonunda. Lütfen torbalara çeşidini ve yılını yazın." }, hoursAgo: 20 },
    { id: "g6", parent: "g5", author: ADDRESS.reader, title: null, body: { en: "I can bring beans, three old varieties.", tr: "Fasulye getirebilirim, üç eski çeşit var." }, hoursAgo: 14 },
    { id: "g7", parent: null, author: ADDRESS.reader, title: { en: "What eats holes into chard?", tr: "Pazıda bu delikleri ne açıyor?" }, body: { en: "Round holes, about 3 mm, only on the lower leaves. I never see an animal.", tr: "Yuvarlak, 3 mm kadar, yalnızca alt yapraklarda. Hiç hayvan görmüyorum." }, hoursAgo: 96 },
    { id: "g8", parent: "g7", author: ADDRESS.cycling, title: null, body: { en: "Flea beetles. A fine net from the start of April solved it here.", tr: "Yaprak piresi. Nisan başında örttüğüm ince tül burada çözdü." }, hoursAgo: 90 },
  ],
  photography: [
    { id: "p1", parent: null, author: ADDRESS.photos, title: { en: "How do you archive raw files?", tr: "Ham dosyaları nasıl arşivliyorsunuz?" }, body: { en: "Two disks at home and one at a friend's place is my current answer. I am curious about yours.", tr: "Şimdilik evde iki disk, bir arkadaşta bir disk. Sizin yönteminizi merak ediyorum." }, hoursAgo: 70 },
    { id: "p2", parent: "p1", author: ADDRESS.own, title: null, body: { en: "The same, and once a year I open random files from the oldest disk.", tr: "Aynısı, bir de yılda bir en eski diskten rastgele dosyalar açıyorum." }, hoursAgo: 66 },
  ],
  fieldnote: [
    { id: "f1", parent: null, author: ADDRESS.docs, title: same("3.2 is published"), body: same("Faster search and ISO dates. The checksum is on the install page."), hoursAgo: 290 },
  ],
};
