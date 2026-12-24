// PROTOTYPE mock data. In-memory only; reload resets everything.
export type Lang = 'nl' | 'zh'
export type Entry = { head: string; pron?: string; gloss: string; gram?: string }
export type Item = { id: string; head: string; gloss: string; kind: 'Word' | 'Sentence' | 'Correction'; origin: string; due: string; note: string; suspended: boolean; original?: string }
export type Mis = { id: string; fix: string; why: string; pid: string }
export type Msg = { r: 'P' | 'L' | 'F'; t: string; fb?: { orig: string; fix: string; why: string }; evaluated?: boolean }
export type Proposal = { id: string; kind: 'Correction' | 'Word'; text: string; en: string; state: null | 'added' | 'dismissed'; mis?: string }
export type Conv = { id: string; title: string; scenario: string; when: string; level: string; msgs: Msg[]; mis: Record<string, Mis>; proposals: Proposal[] }
export type CardQ = { itemId: string; dir: 'Recognition' | 'Production' }
export type LangData = {
  name: string; short: string; level: string; levels: string[]; cjk?: boolean
  streak: number; known: number; week: number[]
  dict: Record<string, Entry>; items: Item[]; queue: CardQ[]; convs: Conv[]
  suggestions: string[]; replies: string[]; fallback: Record<string, string>
}

// Text markup: "{{surface|misId}}" marks a mistake span. zh text is pre-tokenised with spaces.
export const DATA: Record<Lang, LangData> = {
  nl: {
    name: 'Dutch', short: 'NL', level: 'A2', levels: ['A1', 'A2', 'B1', 'B2', 'C1', 'C2'],
    streak: 12, known: 412, week: [22, 30, 18, 41, 35, 12, 28],
    dict: {
      goedemorgen: { head: 'goedemorgen', gloss: 'good morning', gram: 'interjection' },
      brood: { head: 'brood', gloss: 'bread', gram: 'het · broden' },
      croissant: { head: 'croissant', gloss: 'croissant', gram: 'de · croissants' },
      kost: { head: 'kosten', gloss: 'to cost', gram: 'verb · kostte, gekost' },
      hoeveel: { head: 'hoeveel', gloss: 'how much, how many', gram: 'adverb' },
      natuurlijk: { head: 'natuurlijk', gloss: 'of course; natural', gram: 'adverb' },
      regent: { head: 'regenen', gloss: 'to rain', gram: 'verb · regende, geregend' },
      tasje: { head: 'tas', gloss: 'bag (tasje: small bag)', gram: 'de · tassen' },
      paraplu: { head: 'paraplu', gloss: 'umbrella', gram: "de · paraplu's" },
      alsjeblieft: { head: 'alsjeblieft', gloss: 'please; here you are', gram: 'interjection' },
      wil: { head: 'willen', gloss: 'to want', gram: 'verb · wilde, gewild' },
      twee: { head: 'twee', gloss: 'two', gram: 'numeral' },
      vijftig: { head: 'vijftig', gloss: 'fifty', gram: 'numeral' },
      euro: { head: 'euro', gloss: 'euro', gram: "de · euro's" },
    },
    items: [
      { id: 'n1', head: 'brood', gloss: 'bread', kind: 'Word', origin: 'Starter deck', due: 'Today', note: '', suspended: false },
      { id: 'n2', head: 'kosten', gloss: 'to cost', kind: 'Word', origin: 'Dictionary', due: 'Today', note: 'Separable? No.', suspended: false },
      { id: 'n3', head: 'tas', gloss: 'bag', kind: 'Word', origin: 'Tutor', due: 'In 3 days', note: '', suspended: false },
      { id: 'n4', head: 'Hoeveel kost het?', gloss: 'How much is it?', kind: 'Correction', origin: 'Evaluator', due: 'Tomorrow', note: '', suspended: false, original: 'Hoeveel het kost?' },
      { id: 'n5', head: 'natuurlijk', gloss: 'of course', kind: 'Word', origin: 'Starter deck', due: 'Today', note: '', suspended: false },
    ],
    queue: [{ itemId: 'n1', dir: 'Recognition' }, { itemId: 'n2', dir: 'Production' }, { itemId: 'n5', dir: 'Recognition' }, { itemId: 'n4', dir: 'Production' }],
    convs: [
      {
        id: 'c1', title: 'At the bakery', when: 'Today', level: 'A2',
        scenario: 'You are buying breakfast. The Partner is the baker.',
        msgs: [
          { r: 'P', t: 'Goedemorgen! Wat mag het zijn?' },
          { r: 'L', t: 'Ik wil {{twee croissant|m1}}, alsjeblieft.', evaluated: true },
          { r: 'P', t: 'Natuurlijk. Verder nog iets?' },
          { r: 'L', t: '{{Hoeveel het kost?|m2}}', evaluated: true },
          { r: 'F', t: '', fb: { orig: 'Hoeveel het kost?', fix: 'Hoeveel kost het?', why: 'In a question the verb comes straight after the question word.' } },
          { r: 'P', t: 'Hè? Probeer het nog eens!' },
          { r: 'L', t: 'Hoeveel kost het?', evaluated: true },
          { r: 'P', t: 'Vier euro vijftig. Het regent, heeft u een tasje nodig?' },
        ],
        mis: {
          m1: { id: 'm1', fix: 'twee croissants', why: 'After a number the noun is plural.', pid: 'p1' },
          m2: { id: 'm2', fix: 'Hoeveel kost het?', why: 'In a question the verb comes straight after the question word.', pid: 'p2' },
        },
        proposals: [
          { id: 'p1', kind: 'Correction', text: 'Ik wil twee croissants, alsjeblieft.', en: 'I would like two croissants, please.', state: null, mis: 'm1' },
          { id: 'p2', kind: 'Correction', text: 'Hoeveel kost het?', en: 'How much is it?', state: null, mis: 'm2' },
          { id: 'p3', kind: 'Word', text: 'tasje', en: 'small bag', state: null },
        ],
      },
      { id: 'c2', title: 'Asking for directions', when: 'Tue', level: 'A2', scenario: 'You are lost in Utrecht. The Partner is a passer-by.', msgs: [{ r: 'P', t: 'Kan ik je helpen?' }], mis: {}, proposals: [] },
      { id: 'c3', title: 'Weekend plans', when: 'Last week', level: 'A1', scenario: 'A colleague asks about your weekend.', msgs: [{ r: 'P', t: 'Wat ga je dit weekend doen?' }], mis: {}, proposals: [] },
    ],
    suggestions: ['Returning a jacket', 'Booking a table', 'Small talk with a neighbour'],
    replies: ['Oké, dat begrijp ik.', 'Leuk! En verder?', 'Dat is goed. Nog iets?', 'Prima, dank je wel.'],
    fallback: { umbrella: 'paraplu', bread: 'brood', bag: 'tas' },
  },
  zh: {
    name: 'Chinese', short: '中文', level: 'HSK 3', levels: ['HSK 1', 'HSK 2', 'HSK 3', 'HSK 4', 'HSK 5', 'HSK 6', 'HSK 7', 'HSK 8', 'HSK 9'], cjk: true,
    streak: 30, known: 880, week: [15, 24, 31, 20, 27, 33, 21],
    dict: {
      你好: { head: '你好', pron: 'nǐ hǎo', gloss: 'hello' },
      想: { head: '想', pron: 'xiǎng', gloss: 'to want; to think' },
      喝: { head: '喝', pron: 'hē', gloss: 'to drink' },
      什么: { head: '什么', pron: 'shénme', gloss: 'what' },
      咖啡: { head: '咖啡', pron: 'kāfēi', gloss: 'coffee' },
      牛奶: { head: '牛奶', pron: 'niúnǎi', gloss: 'milk' },
      冰: { head: '冰', pron: 'bīng', gloss: 'ice' },
      加: { head: '加', pron: 'jiā', gloss: 'to add' },
      谢谢: { head: '谢谢', pron: 'xièxie', gloss: 'thank you' },
      要: { head: '要', pron: 'yào', gloss: 'to want; will' },
      个: { head: '个', pron: 'gè', gloss: 'general measure word' },
      杯: { head: '杯', pron: 'bēi', gloss: 'cup; measure word for drinks' },
      好的: { head: '好的', pron: 'hǎo de', gloss: 'OK' },
    },
    items: [
      { id: 'z1', head: '咖啡', gloss: 'coffee', kind: 'Word', origin: 'Starter deck', due: 'Today', note: '', suspended: false },
      { id: 'z2', head: '牛奶', gloss: 'milk', kind: 'Word', origin: 'Starter deck', due: 'Today', note: '', suspended: false },
      { id: 'z3', head: '冰', gloss: 'ice', kind: 'Word', origin: 'Tutor', due: 'In 2 days', note: '', suspended: false },
    ],
    queue: [{ itemId: 'z1', dir: 'Recognition' }, { itemId: 'z2', dir: 'Production' }],
    convs: [
      {
        id: 'c1', title: 'At a café', when: 'Today', level: 'HSK 3',
        scenario: 'You are ordering a drink. The Partner is the barista.',
        msgs: [
          { r: 'P', t: '你好 ！ 你 想 喝 什么 ？' },
          { r: 'L', t: '我 要 {{一 个 咖啡|m1}} 。', evaluated: true },
          { r: 'P', t: '好的 。 要 加 牛奶 吗 ？' },
          { r: 'L', t: '{{我 不 喝 了 牛奶|m2}} 。', evaluated: true },
          { r: 'F', t: '', fb: { orig: '我不喝了牛奶', fix: '我不喝牛奶', why: 'Drop 了: 不 + verb states a habit or preference.' } },
          { r: 'P', t: '没 关系 ， 再 说 一 次 ？' },
        ],
        mis: {
          m1: { id: 'm1', fix: '一杯咖啡', why: 'Drinks take the measure word 杯 (cup), not 个.', pid: 'p1' },
          m2: { id: 'm2', fix: '我不喝牛奶', why: 'Drop 了: 不 + verb states a habit or preference.', pid: 'p2' },
        },
        proposals: [
          { id: 'p1', kind: 'Correction', text: '我要一杯咖啡。', en: 'I want a cup of coffee.', state: null, mis: 'm1' },
          { id: 'p2', kind: 'Correction', text: '我不喝牛奶。', en: "I don't drink milk.", state: null, mis: 'm2' },
          { id: 'p3', kind: 'Word', text: '杯', en: 'cup (measure word)', state: null },
        ],
      },
      { id: 'c2', title: 'Taking a taxi', when: 'Mon', level: 'HSK 2', scenario: 'You need to get to the station.', msgs: [{ r: 'P', t: '你好 ， 去 哪儿 ？' }], mis: {}, proposals: [] },
    ],
    suggestions: ['Buying a train ticket', 'Meeting a colleague', 'At the pharmacy'],
    replies: ['好的 。', '没 问题 ！', '还 要 别的 吗 ？', '谢谢 你 ！'],
    fallback: { cup: '杯', milk: '牛奶', ice: '冰' },
  },
}
