import { BookOpen, ChartLine, Layers, MessageCircle, MessagesSquare, RotateCcw, Settings, ChevronLeft, Check as Tick } from 'lucide-react'
import { Bar, Button, Count, Field, Row, Stage, Window, Phone, Popover, type Act } from './kit'
import './nav.css'

// PROTOTYPE, throwaway: "UX and navigation" (#12), variant D as a product shot.
// The Learner opens a previous Conversation, clicks the mistake the Evaluator
// highlighted, and accepts the Correction; the Proposals count rolls down.
// Wide: the main-function bar is a left rail. Compact: the same app in a
// narrow window, where the bar becomes bottom tabs. Tutor bubble bottom-right
// throughout. Language lives in Settings (shown on the Settings item only).
//
// Lucide on purpose: shadcn/ui, the chosen frontend kit, ships Lucide.
// Real strings: the nav labels, the Conversation title, the three chat
// messages, the correction and its reason, the Proposals count.

type S = { view: 'list' | 'chat'; pop: boolean; added: boolean; proposals: number; fixed: boolean }

const initial: S = { view: 'list', pop: false, added: false, proposals: 3, fixed: false }
const poster: S = { view: 'chat', pop: true, added: false, proposals: 3, fixed: false }

const NAV = [
  { k: 'review', label: 'Review', icon: RotateCcw, count: '34' },
  { k: 'convo', label: 'Conversations', icon: MessagesSquare },
  { k: 'cards', label: 'Cards', icon: Layers },
  { k: 'progress', label: 'Progress', icon: ChartLine },
]

async function script(a: Act<S>) {
  await a.wait(900)
  a.mark('open')
  await a.click({ at: 'bakery', x: 0.7, y: 0.5 })
  await a.set({ view: 'chat' })
  await a.wait(1100)
  a.mark('mistake')
  await a.move('mistake')
  await a.click()
  await a.set({ pop: true })
  await a.wait(1600)
  a.mark('add')
  await a.move({ at: 'add', x: 0.82, y: 0.6 })
  await a.click()
  await a.set({ added: true })
  await a.wait(500)
  await a.set({ pop: false, fixed: true })
  await a.wait(250)
  await a.set({ proposals: 2 })
  a.mark('payoff')
  await a.move('rest')
  await a.wait(2200)
  // Reset with a seen cause: back to the list; the chat's state resets while it's hidden
  await a.click('back')
  await a.set({ view: 'list' })
  await a.wait(400)
  a.snap({ added: false, proposals: 3, fixed: false })
  await a.move('rest-list')
  await a.wait(300)
}

function Rail({ compact }: { compact: boolean }) {
  const items = NAV.map(({ k, label, icon: I, count }) => (
    <div key={k} className="ln-nav" data-on={k === 'convo' || undefined}>
      <I size={16} strokeWidth={2} />
      <span>{label}</span>
      {count && !compact && <span className="ln-nav-count">{count}</span>}
    </div>
  ))
  if (compact)
    return (
      <div className="ln-tabs">
        {items}
        <div className="ln-nav">
          <Settings size={16} strokeWidth={2} />
          <span>Settings</span>
        </div>
      </div>
    )
  return (
    <div className="ln-rail">
      {items}
      <div className="ln-rail-foot">
        <div className="ln-nav">
          <Settings size={16} strokeWidth={2} />
          <span>Settings</span>
          <span className="ln-lang">NL</span>
        </div>
      </div>
    </div>
  )
}

function List({ compact }: { compact: boolean }) {
  return (
    <div className="ln-list">
      {compact && <div className="ln-h">Conversations</div>}
      <div className="ln-new">
        <Field value="" className="ln-field" placeholder="New conversation: pick a topic" />
        <Button variant="primary">Start</Button>
      </div>
      <div className="ln-sugg">
        <Bar w={112} h={22} r={11} tone={1} />
        <Bar w={92} h={22} r={11} tone={1} />
        <Bar w={128} h={22} r={11} tone={1} />
      </div>
      <div className="ln-sub">Previous</div>
      <div className="ln-rows">
        <Row data-target="bakery" data-cursor="pointer" lead={<span className="ln-ic"><BookOpen size={14} /></span>} title="At the bakery" subtitle="Today · A2" meta="›" />
        {[[120, 70], [96, 84], [138, 60]].map(([t, s], i) => (
          <Row key={i} lead={<span className="ln-ic ln-ic--q" />} title={<Bar w={t} h={7} tone={3} />} subtitle={<Bar w={s} h={6} tone={2} />} />
        ))}
      </div>
    </div>
  )
}

function Chat({ s }: { s: S }) {
  return (
    <div className="ln-chat">
      <div className="ln-chat-head">
        <span className="ln-back" data-target="back" data-cursor="pointer" aria-label="Back to Conversations"><ChevronLeft size={18} /></span>
        <span className="ln-chat-title">At the bakery</span>
      </div>
      <div className="ln-thread">
        <div className="ln-b ln-b--p">Goedemorgen! Wat mag het zijn?</div>
        <div className="ln-b ln-b--l" data-target="lbub">
          <span>
            Ik wil{' '}
            <span className="ln-mis" data-fixed={s.fixed || undefined} data-target="mistake" data-cursor="pointer">twee croissant</span>, alsjeblieft.
          </span>
        </div>
        <div className="ln-b ln-b--p">Natuurlijk. Verder nog iets?</div>
        <div className="ln-b ln-b--l">Nee, dank u. Hoeveel kost het?</div>
        <div className="ln-b ln-b--p">Vier euro vijftig, alstublieft.</div>
      </div>
      <div className="ln-foot">
        <div className="ln-tray">
          <span className="ln-tray-n"><Count value={s.proposals} duration={500} /></span> Proposals
        </div>
        <Field value="" className="ln-field" placeholder="Reply in Dutch" />
      </div>
    </div>
  )
}

export default function LingoNav() {
  return (
    <Stage
      width={960}
      height={540}
      compact={{ below: 640, width: 358, height: 620 }}
      initial={initial}
      poster={poster}
      script={script}
      cursor={{ at: { wide: { x: 700, y: 300 }, compact: { x: 250, y: 330 } } }}
      className="ln"
    >
      {(s, rect, layout) => {
        const compact = layout === 'compact'
        const b = rect('lbub')
        const pw = compact ? 280 : 300
        const app = (
          <div className="ln-body">
            <div className="ln-page" data-on={s.view === 'list' || undefined}><List compact={compact} /></div>
            <div className="ln-page" data-on={s.view === 'chat' || undefined}><Chat s={s} /></div>
            <div className="ln-tutor" aria-label="Tutor"><MessageCircle size={20} strokeWidth={2} /></div>
            {compact && <Rail compact />}
          </div>
        )
        return (
          <>
            {compact ? (
              <Phone width={326} className="ln-phone">{app}</Phone>
            ) : (
              <Window className="ln-win" title="Conversations" sidebar={<Rail compact={false} />} sidebarWidth={176}>
                {app}
              </Window>
            )}
            <div data-target="rest" className="ln-rest" style={compact ? { left: 220, top: 420 } : { left: 760, top: 250 }} />
            <div data-target="rest-list" className="ln-rest" style={compact ? { left: 250, top: 330 } : { left: 700, top: 300 }} />
            <Popover
              show={s.pop}
              className="ln-pop"
              origin="top left"
              style={{ left: Math.max(16, b.x + b.width - pw), top: b.y + b.height + 6, width: pw }}
            >
              <div className="ln-pop-k">Correction</div>
              <div className="ln-pop-fix"><s>twee croissant</s> → <b>twee croissants</b></div>
              <div className="ln-pop-why">After a number the noun is plural.</div>
              <div className="ln-pop-act">
                <Button variant="primary" size={compact ? 'small' : 'medium'} data-target="add" icon={s.added ? <Tick size={14} /> : undefined}>{s.added ? 'Added' : 'Add Correction'}</Button>
                <Button variant="ghost" size={compact ? 'small' : 'medium'}>Dismiss</Button>
              </div>
            </Popover>
          </>
        )
      }}
    </Stage>
  )
}
