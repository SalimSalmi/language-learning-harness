// PROTOTYPE, throwaway: "UX and navigation" (#12). A usable version of variant D
// in the design language of the stageshow demo. Mock data, in memory only.
// Decided so far: start on Review; one bar for the main functions (rail when wide,
// bottom tabs when narrow); Settings at the end of the bar holds the language;
// Conversations list -> centred chat; Tutor bubble bottom-right; mistake/lookup
// opens a popover next to the message when wide, a bottom sheet when narrow.
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { BookOpen, ChartLine, Check, ChevronLeft, ChevronRight, Layers, MessageCircle, MessagesSquare, Plus, RotateCcw, Search, Send, Settings, Undo2, X } from 'lucide-react'
import { DATA, type Conv, type Item, type Lang, type LangData } from './data'
import './app.css'

type Screen = 'review' | 'convo' | 'cards' | 'progress' | 'settings'
type Sel = { kind: 'word' | 'mis'; key: string; anchor: DOMRect } | null
type TutorMsg = { r: 'me' | 'tutor'; t: string }

const NAV: { k: Screen; label: string; icon: typeof RotateCcw }[] = [
  { k: 'review', label: 'Review', icon: RotateCcw },
  { k: 'convo', label: 'Conversations', icon: MessagesSquare },
  { k: 'cards', label: 'Cards', icon: Layers },
  { k: 'progress', label: 'Progress', icon: ChartLine },
]

function useNarrow() {
  const q = '(max-width: 799px)'
  const [n, set] = useState(() => matchMedia(q).matches)
  useEffect(() => {
    const m = matchMedia(q)
    const on = () => set(m.matches)
    m.addEventListener('change', on)
    return () => m.removeEventListener('change', on)
  }, [])
  return n
}

let uid = 0
const nid = (p: string) => `${p}${Date.now().toString(36)}${uid++}`

export default function App() {
  const narrow = useNarrow()
  const [db, setDb] = useState(() => structuredClone(DATA))
  const [lang, setLang] = useState<Lang>('nl')
  const [screen, setScreen] = useState<Screen>('review')
  const [convId, setConvId] = useState<string | null>(null)
  const [cardId, setCardId] = useState<string | null>(null)
  const [sel, setSel] = useState<Sel>(null)
  const [tutor, setTutor] = useState(false)
  const [tmsgs, setTmsgs] = useState<TutorMsg[]>([])
  const [chips, setChips] = useState<{ id: string; label: string; itemId: string }[]>([])
  const [pinyin, setPinyin] = useState(true)
  const [theme, setTheme] = useState<'system' | 'light' | 'dark'>('system')
  const [flipped, setFlipped] = useState(false)
  const [topic, setTopic] = useState('')
  const [tray, setTray] = useState(false)
  const [cq, setCq] = useState('')
  const end = useRef<HTMLDivElement>(null)
  const D = db[lang]
  const edit = (fn: (d: LangData) => void) => setDb((prev) => { const next = structuredClone(prev); fn(next[lang]); return next })

  useEffect(() => { document.documentElement.dataset.theme = theme }, [theme])

  const go = (s: Screen) => { setScreen(s); setConvId(null); setCardId(null); setSel(null); setFlipped(false) }
  const conv = D.convs.find((c) => c.id === convId) ?? null
  useEffect(() => { end.current?.scrollIntoView({ block: 'end' }) }, [convId, conv?.msgs.length])
  const due = D.queue.length

  const addItem = (head: string, gloss: string, origin: string, kind: Item['kind'] = 'Word', extra: Partial<Item> = {}) => {
    const existing = D.items.find((i) => i.head === head)
    if (existing) return existing.id
    const id = nid('i')
    edit((d) => {
      d.items.unshift({ id, head, gloss, kind, origin, due: 'Today', note: '', suspended: false, ...extra })
      d.queue.push({ itemId: id, dir: 'Recognition' })
      if (kind !== 'Correction') d.queue.push({ itemId: id, dir: 'Production' })
    })
    return id
  }

  // ---- text with tappable words and mistakes ----
  const Words = ({ text, convo }: { text: string; convo?: Conv }) => {
    const sep = D.cjk ? '' : ' '
    const word = (tok: string, i: number) => {
      const k = tok.replace(/[.,!?？！。，()]/g, '').toLowerCase()
      const e = D.dict[k]
      if (!e) return <span key={i}>{tok}</span>
      const inner = D.cjk && pinyin ? <ruby>{tok}<rt>{e.pron}</rt></ruby> : tok
      return (
        <span key={i}>
          <span className="w" data-on={(sel?.kind === 'word' && sel.key === k) || undefined}
            onClick={(ev) => { ev.stopPropagation(); setSel({ kind: 'word', key: k, anchor: (ev.currentTarget.closest('.b, .rv-face') ?? ev.currentTarget).getBoundingClientRect() }) }}>{inner}</span>
        </span>
      )
    }
    return (
      <>
        {text.split(/(\{\{.+?\|\w+\}\})/).filter(Boolean).map((part, pi) => {
          const m = part.match(/\{\{(.+?)\|(\w+)\}\}/)
          if (m && convo) {
            const mis = convo.mis[m[2]]
            const p = convo.proposals.find((x) => x.id === mis.pid)
            return (
              <span key={pi}>
                <span className="mis" data-state={p?.state ?? 'open'} data-on={(sel?.kind === 'mis' && sel.key === m[2]) || undefined}
                  onClick={(ev) => { ev.stopPropagation(); setSel({ kind: 'mis', key: m[2], anchor: (ev.currentTarget.closest('.b') ?? ev.currentTarget).getBoundingClientRect() }) }}>
                  {m[1].split(' ').join(sep)}
                </span>
              </span>
            )
          }
          return part.split(D.cjk ? / +/ : /(\s+)/).filter(Boolean).map((t, i) => (/^\s+$/.test(t) ? t : word(t, pi * 100 + i)))
        })}
      </>
    )
  }

  // ---- selection body (popover or sheet) ----
  const setProposal = (pid: string, state: 'added' | 'dismissed') => {
    if (!conv) return
    const p = conv.proposals.find((x) => x.id === pid)!
    if (state === 'added') {
      const mis = p.mis ? conv.mis[p.mis] : undefined
      addItem(p.text, p.en, 'Evaluator', p.kind === 'Correction' ? 'Correction' : 'Word', mis ? { original: conv.msgs.find((m) => m.t.includes(`|${p.mis}}}`))?.t.replace(/\{\{(.+?)\|\w+\}\}/, '$1').replace(/ /g, D.cjk ? '' : ' ') } : {})
    }
    edit((d) => { d.convs.find((c) => c.id === conv.id)!.proposals.find((x) => x.id === pid)!.state = state })
  }
  const selBody = () => {
    if (!sel) return null
    if (sel.kind === 'word') {
      const e = D.dict[sel.key]
      const have = D.items.some((i) => i.head === e.head)
      return (
        <>
          <div className="pk">Dictionary</div>
          <div className="pfix"><b>{e.head}</b>{e.pron && <span className="muted"> {e.pron}</span>}</div>
          <div className="pwhy">{e.gloss}{e.gram && <span className="muted"> · {e.gram}</span>}</div>
          <div className="pact">
            {have ? <span className="muted small"><Check size={14} /> In your cards</span>
              : <button className="btn pri" onClick={() => addItem(e.head, e.gloss, 'Dictionary')}><Plus size={14} />Add to cards</button>}
            <button className="btn ghost" onClick={() => { askTutor(`What does ${e.head} mean and how do I use it?`); setSel(null) }}>Ask Tutor</button>
          </div>
        </>
      )
    }
    const mis = conv!.mis[sel.key]
    const p = conv!.proposals.find((x) => x.id === mis.pid)!
    const orig = conv!.msgs.find((m) => m.t.includes(`|${sel.key}}}`))!.t.match(/\{\{(.+?)\|/)![1].split(' ').join(D.cjk ? '' : ' ')
    return (
      <>
        <div className="pk">Correction</div>
        <div className="pfix"><s className="muted">{orig}</s> → <b>{mis.fix}</b></div>
        <div className="pwhy">{mis.why}</div>
        <div className="pact">
          {p.state === null ? (
            <>
              <button className="btn pri" onClick={() => setProposal(p.id, 'added')}>Add Correction</button>
              <button className="btn ghost" onClick={() => { setProposal(p.id, 'dismissed'); setSel(null) }}>Dismiss</button>
            </>
          ) : (
            <span className="muted small">{p.state === 'added' ? <><Check size={14} /> Added to your cards</> : 'Dismissed'}</span>
          )}
        </div>
      </>
    )
  }

  // ---- tutor ----
  const tutorContext = () =>
    screen === 'convo' && conv ? `Conversation · ${conv.title}`
      : screen === 'review' && D.queue[0] ? `Card · ${D.items.find((i) => i.id === D.queue[0].itemId)?.head}`
        : screen === 'cards' && cardId ? `Item · ${D.items.find((i) => i.id === cardId)?.head}`
          : NAV.find((n) => n.k === screen)?.label ?? 'Settings'
  const askTutor = (q: string) => {
    setTutor(true)
    const word = lang === 'nl' ? { head: 'paraplu', gloss: 'umbrella' } : { head: '杯', gloss: 'cup; measure word for drinks' }
    const itemId = addItem(word.head, word.gloss, 'Tutor')
    setTmsgs((m) => [...m, { r: 'me', t: q }, { r: 'tutor', t: `(canned) Good question. Here is a short explanation in English, with an example. I added “${word.head}” to your cards.` }])
    setChips((c) => [...c, { id: nid('c'), label: word.head, itemId }])
  }
  const undoChip = (id: string) => {
    const c = chips.find((x) => x.id === id)!
    edit((d) => { d.items = d.items.filter((i) => i.id !== c.itemId); d.queue = d.queue.filter((q) => q.itemId !== c.itemId) })
    setChips((cs) => cs.filter((x) => x.id !== id))
  }

  // ---- keyboard: space flips, 1-4 rates, Esc closes ----
  const rate = () => { edit((d) => { d.queue.shift() }); setFlipped(false); setSel(null) }
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { setSel(null); setTutor(false); return }
      if ((e.target as HTMLElement).closest('input, textarea, select')) return
      if (screen === 'review' && due) {
        if (e.key === ' ') { e.preventDefault(); setFlipped(true) }
        if (flipped && ['1', '2', '3', '4'].includes(e.key)) rate()
      }
    }
    addEventListener('keydown', on)
    return () => removeEventListener('keydown', on)
  })

  const title = screen === 'settings' ? 'Settings' : NAV.find((n) => n.k === screen)!.label

  return (
    <div className="app" data-chat={(screen === 'convo' && !!conv) || undefined} data-tray={(screen === 'convo' && !!conv && tray) || undefined} onClick={() => setSel(null)}>
      <nav className="bar">
        {NAV.map(({ k, label, icon: I }) => (
          <button key={k} className="nav" data-on={screen === k || undefined} onClick={() => go(k)}>
            <I size={narrow ? 20 : 16} strokeWidth={2} />
            <span>{label}</span>
            {k === 'review' && due > 0 && <span className="count">{due}</span>}
          </button>
        ))}
        <div className="grow" />
        <button className="nav" data-on={screen === 'settings' || undefined} onClick={() => go('settings')}>
          <Settings size={narrow ? 20 : 16} strokeWidth={2} />
          <span>Settings</span>
          {!narrow && <span className="tag">{D.short}</span>}
        </button>
      </nav>

      <main className="main">
        {!(screen === 'convo' && conv) && !(narrow && screen === 'cards' && cardId) && <header className="top">{title}</header>}
        {screen === 'review' && Review()}
        {screen === 'convo' && (conv ? Chat(conv) : ConvList())}
        {screen === 'cards' && Cards()}
        {screen === 'progress' && Progress()}
        {screen === 'settings' && SettingsPage()}
      </main>

      {/* selection: popover beside the message when wide, bottom sheet when narrow */}
      {sel && !narrow && (
        <div className="pop" onClick={(e) => e.stopPropagation()}
          style={{ top: Math.min(sel.anchor.bottom + 6, innerHeight - 200), left: Math.max(16, Math.min(sel.anchor.right - 300, innerWidth - 316)) }}>
          {selBody()}
        </div>
      )}
      {sel && narrow && (
        <>
          <div className="scrim" />
          <div className="sheet" onClick={(e) => e.stopPropagation()}><div className="grab" />{selBody()}</div>
        </>
      )}

      {/* tutor */}
      {tutor && narrow && <div className="scrim" onClick={(e) => { e.stopPropagation(); setTutor(false) }} />}
      {tutor ? (
        <div className="tutor" onClick={(e) => e.stopPropagation()}>
          <div className="tutor-head"><b>Tutor</b><span className="muted small grow">Not saved</span><button className="icon" onClick={() => setTutor(false)} aria-label="Close Tutor"><X size={16} /></button></div>
          <div className="muted small ctx">Sees: {tutorContext()}</div>
          <div className="tutor-log">
            {tmsgs.length === 0 && <div className="muted small">Ask anything about {D.name} in English.</div>}
            {tmsgs.map((m, i) => <div key={i} className={`b ${m.r === 'me' ? 'b-l' : 'b-p'}`}>{m.t}</div>)}
            {chips.length > 0 && <div className="chips">{chips.map((c) => <span key={c.id} className="chip"><Check size={12} />{c.label} added<button onClick={() => undoChip(c.id)}><Undo2 size={12} />Undo</button></span>)}</div>}
          </div>
          <Composer placeholder={`Why is it ${lang === 'nl' ? '“kost het”' : '杯 and not 个'}?`} onSend={askTutor} />
        </div>
      ) : (
        <button className="fab" aria-label="Open Tutor" onClick={(e) => { e.stopPropagation(); setTutor(true) }}><MessageCircle size={20} strokeWidth={2} /></button>
      )}
    </div>
  )

  // ================= screens =================
  function Review() {
    if (!due) return (
      <div className="page center">
        <div className="empty"><Check size={28} /><div className="h2">All done for today</div><div className="muted">Practise in a Conversation instead?</div><button className="btn pri" onClick={() => go('convo')}>Go to Conversations</button></div>
      </div>
    )
    const q = D.queue[0]
    const it = D.items.find((i) => i.id === q.itemId)!
    const front = q.dir === 'Recognition' ? it.head : it.gloss
    const back = q.dir === 'Recognition' ? it.gloss : it.head
    return (
      <div className="page center">
        <div className="muted small">{due} due · {q.dir}</div>
        <div className="rv-card" onClick={(e) => { e.stopPropagation(); setFlipped(true) }}>
          <div className="rv-face">{q.dir === 'Recognition' ? <Words text={D.cjk ? front.split('').join(' ') : front} /> : front}</div>
          {flipped && <><div className="rv-rule" /><div className="rv-back">{back}</div>{it.note && <div className="muted small">{it.note}</div>}</>}
        </div>
        {flipped ? (
          <div className="rates">
            {['Again', 'Hard', 'Good', 'Easy'].map((r, i) => <button key={r} className={`btn rate${r === 'Good' ? ' pri' : ''}`} onClick={rate}>{r}{!narrow && <kbd>{i + 1}</kbd>}</button>)}
          </div>
        ) : (
          <button className="btn pri wide" onClick={() => setFlipped(true)}>Show answer{!narrow && <kbd>Space</kbd>}</button>
        )}
      </div>
    )
  }

  function ConvList() {
    const start = (t: string) => {
      if (!t.trim()) return
      const id = nid('c')
      edit((d) => d.convs.unshift({ id, title: t, when: 'Now', level: d.level, scenario: `Scenario for “${t}” (generated, editable).`, msgs: [{ r: 'P', t: d.replies[0] }], mis: {}, proposals: [] }))
      setConvId(id)
    }
    return (
      <div className="page">
        <form className="row" onSubmit={(e) => { e.preventDefault(); start(topic) }}>
          <input className="field grow" value={topic} onChange={(e) => setTopic(e.target.value)} placeholder="New conversation: pick a topic" />
          <button className="btn pri">Start</button>
        </form>
        <div className="sugg">{D.suggestions.map((s) => <button key={s} className="pill" onClick={() => start(s)}>{s}</button>)}</div>
        <div className="sub">Previous</div>
        <div className="list">
          {D.convs.map((c) => {
            const open = c.proposals.filter((p) => !p.state).length
            return (
              <button key={c.id} className="li" onClick={() => setConvId(c.id)}>
                <span className="ic"><BookOpen size={14} /></span>
                <span className="grow"><span className="li-t">{c.title}</span><span className="li-s">{c.when} · {c.level}{open ? ` · ${open} Proposal${open > 1 ? 's' : ''}` : ''}</span></span>
                <ChevronRight size={16} className="faint" />
              </button>
            )
          })}
        </div>
      </div>
    )
  }

  function Chat(c: Conv) {
    const open = c.proposals.filter((p) => !p.state)
    const send = (text: string) => {
      const t = D.cjk ? text.split('').join(' ') : text
      const hit = Object.keys(D.fallback).find((en) => text.toLowerCase().includes(en))
      edit((d) => {
        const cc = d.convs.find((x) => x.id === c.id)!
        cc.msgs.push({ r: 'L', t, evaluated: false })
        cc.msgs.push({ r: 'P', t: d.replies[cc.msgs.length % d.replies.length] })
      })
      // the Evaluator runs after the turn, async; it never blocks the Partner
      setTimeout(() => edit((d) => {
        const cc = d.convs.find((x) => x.id === c.id)!
        const m = [...cc.msgs].reverse().find((x) => x.r === 'L')!
        m.evaluated = true
        if (hit) cc.proposals.push({ id: nid('p'), kind: 'Word', text: d.fallback[hit], en: hit, state: null })
      }), 1200)
    }
    return (
      <div className="chat">
        <div className="chat-head">
          <button className="icon" onClick={() => { setConvId(null); setSel(null); setTray(false) }} aria-label="Back to Conversations"><ChevronLeft size={18} /></button>
          <div className="grow"><div className="chat-title">{c.title}</div><div className="muted small">{c.scenario}</div></div>
        </div>
        <div className="thread">
          {c.msgs.map((m, i) =>
            m.r === 'F' ? (
              <div key={i} className="fb"><b>Coach</b> You wrote <s>{m.fb!.orig}</s>. Try <b>{m.fb!.fix}</b>. {m.fb!.why}</div>
            ) : (
              <div key={i} className={`b ${m.r === 'L' ? 'b-l' : 'b-p'}`}>
                <Words text={m.t} convo={c} />
                {m.r === 'L' && m.evaluated === false && <div className="eval">Evaluating…</div>}
              </div>
            ),
          )}
          <div ref={end} />
        </div>
        <div className="chat-foot">
          <div className="tray" data-open={tray || undefined}>
            <button className="tray-btn" onClick={(e) => { e.stopPropagation(); setTray(!tray) }}><b>{open.length}</b> Proposal{open.length === 1 ? '' : 's'}</button>
            {tray && (
              <div className="tray-list" onClick={(e) => e.stopPropagation()}>
                {c.proposals.length === 0 && <div className="muted small">Nothing yet. The Evaluator proposes Items as you talk.</div>}
                {c.proposals.map((p) => (
                  <div key={p.id} className="tp" data-done={p.state || undefined}>
                    <span className="grow"><span className="pk">{p.kind}</span><span className="tp-t">{p.text}</span><span className="muted small">{p.en}</span></span>
                    {p.state ? <span className="muted small">{p.state === 'added' ? 'Added' : 'Dismissed'}</span> : (
                      <>
                        <button className="btn small pri" onClick={() => setProposal(p.id, 'added')}>Add</button>
                        <button className="icon" onClick={() => setProposal(p.id, 'dismissed')} aria-label="Dismiss"><X size={14} /></button>
                      </>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
          <Composer placeholder={`Reply in ${D.name}`} onSend={send} />
        </div>
      </div>
    )
  }

  function Cards() {
    const items = D.items.filter((i) => (i.head + i.gloss).toLowerCase().includes(cq.toLowerCase()))
    const it = D.items.find((i) => i.id === cardId)
    const detail = it && (
      <div className="detail">
        {narrow && <button className="back" onClick={() => setCardId(null)}><ChevronLeft size={18} />Cards</button>}
        <div className="pk">{it.kind} · {it.origin}</div>
        <div className="h2">{it.head}</div>
        <div className="muted">{it.gloss}</div>
        {it.original && <div className="small">You wrote: <s className="muted">{it.original}</s></div>}
        <div className="dirs">
          {(it.kind === 'Correction' ? ['Production'] : ['Recognition', 'Production']).map((d) => <div key={d} className="dir"><span className="muted small">{d}</span><span>{it.suspended ? 'Suspended' : it.due}</span></div>)}
        </div>
        <label className="sub">Learner note</label>
        <textarea className="field" rows={3} value={it.note} placeholder="Add a note" onChange={(e) => edit((d) => { d.items.find((x) => x.id === it.id)!.note = e.target.value })} />
        <div className="row">
          <button className="btn" onClick={() => edit((d) => { const x = d.items.find((y) => y.id === it.id)!; x.suspended = !x.suspended })}>{it.suspended ? 'Resume' : 'Suspend'}</button>
          <button className="btn ghost danger" onClick={() => { edit((d) => { d.items = d.items.filter((y) => y.id !== it.id); d.queue = d.queue.filter((y) => y.itemId !== it.id) }); setCardId(null) }}>Delete</button>
        </div>
      </div>
    )
    if (narrow && it) return <div className="page">{detail}</div>
    return (
      <div className="page split">
        <div className="grow">
          <div className="search"><Search size={14} /><input value={cq} onChange={(e) => setCq(e.target.value)} placeholder="Search cards" /></div>
          <div className="list">
            {items.map((i) => (
              <button key={i.id} className="li" data-on={i.id === cardId || undefined} onClick={() => setCardId(i.id)}>
                <span className="grow"><span className="li-t">{i.head}</span><span className="li-s">{i.gloss}</span></span>
                <span className="li-m">{i.suspended ? 'Suspended' : i.due}</span>
              </button>
            ))}
          </div>
        </div>
        {!narrow && <div className="side">{detail ?? <div className="muted small">Select an Item to see its Cards and note.</div>}</div>}
      </div>
    )
  }

  function Progress() {
    const max = Math.max(...D.week)
    const convCount = D.convs.length
    return (
      <div className="page">
        <div className="tiles">
          <div className="tile"><span className="muted small">Streak</span><span className="big">{D.streak}<small> days</small></span></div>
          <div className="tile"><span className="muted small">Conversations</span><span className="big">{convCount}</span></div>
          <div className="tile"><span className="muted small">Words known</span><span className="big">{D.known}</span></div>
          <div className="tile"><span className="muted small">Level</span><span className="big">{D.level}</span></div>
        </div>
        <div className="sub">Reviews this week</div>
        <div className="week">{D.week.map((v, i) => <div key={i} className="wk"><div className="wk-bar" style={{ height: `${(v / max) * 100}%` }} /><span className="muted small">{'MTWTFSS'[i]}</span></div>)}</div>
        <div className="muted small">“Words known” is not defined yet (still fog on the map).</div>
      </div>
    )
  }

  function SettingsPage() {
    return (
      <div className="page narrowcol">
        <div className="group">
          <div className="sub">Language</div>
          <div className="seg">{(Object.keys(db) as Lang[]).map((l) => <button key={l} data-on={l === lang || undefined} onClick={() => { setLang(l); setSel(null) }}>{db[l].name}</button>)}</div>
          <div className="muted small">Cards, reviews, streak, stats and Conversations are kept per language.</div>
        </div>
        <div className="group">
          <div className="sub">{D.name}</div>
          <label className="set"><span>Level</span><select className="field" value={D.level} onChange={(e) => edit((d) => { d.level = e.target.value })}>{D.levels.map((l) => <option key={l}>{l}</option>)}</select></label>
          {D.cjk && <label className="set"><span>Show pinyin</span><input type="checkbox" checked={pinyin} onChange={(e) => setPinyin(e.target.checked)} /></label>}
          <label className="set"><span>New cards per day</span><input className="field num" defaultValue={10} /></label>
        </div>
        <div className="group">
          <div className="sub">App</div>
          <label className="set"><span>Model provider</span><select className="field"><option>Anthropic</option><option>OpenAI</option><option>Google</option><option>OpenRouter</option><option>Local (Ollama / LM Studio)</option></select></label>
          <label className="set"><span>Theme</span><select className="field" value={theme} onChange={(e) => setTheme(e.target.value as typeof theme)}><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
        </div>
      </div>
    )
  }
}

function Composer({ placeholder, onSend }: { placeholder: string; onSend: (t: string) => void }): ReactNode {
  const [v, setV] = useState('')
  return (
    <form className="composer" onClick={(e) => e.stopPropagation()} onSubmit={(e) => { e.preventDefault(); if (v.trim()) { onSend(v.trim()); setV('') } }}>
      <input className="field grow" value={v} onChange={(e) => setV(e.target.value)} placeholder={placeholder} />
      <button className="icon send" aria-label="Send" disabled={!v.trim()}><Send size={16} /></button>
    </form>
  )
}
