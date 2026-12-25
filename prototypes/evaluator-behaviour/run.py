#!/usr/bin/env python3
# /// script
# dependencies = ["anthropic"]
# ///
"""PROTOTYPE, throwaway. Answers wayfinder ticket "Evaluator behaviour" (#11).

Runs the Partner -> Coach -> Evaluator design from "Agent design" (#10) against fixed
Chinese and Dutch transcripts on several OpenRouter models, then writes a markdown report.

    export ANTHROPIC_API_KEY=...                                    # claude-* models, via the anthropic SDK
    uv run prototypes/evaluator-behaviour/run.py                    # default: Haiku, Sonnet, Opus 5.5
    OPENROUTER_API_KEY=... uv run prototypes/evaluator-behaviour/run.py z-ai/glm-5.3:free   # anything else

Each turn is judged independently: the Partner sees the scripted history up to the Learner's
message (its own reply is not fed forward), so every model answers the exact same turns.
The deck, dictionary, tokeniser and lemmatiser are tiny in-memory fakes of the Rust side.
"""
import concurrent.futures as cf
import datetime
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

MODELS = sys.argv[1:] or ["claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5"]
KEY = os.environ.get("OPENROUTER_API_KEY")

# --- fixtures --------------------------------------------------------------------------
# expect: coach True/False/None(either); words = lemmas that should be proposed (any one of a
# tuple counts); correction = should propose one; signals = (lemma, direction, verdict) expected.

LANGS = {
    "zh": dict(
        name="Simplified Chinese",
        level="HSK 3.0 band 2",
        scenario="A small restaurant in Beijing. Partner: the waiter. Learner: a customer eating alone. Goal: order a meal and pay.",
        deck={"你好", "一", "个", "人", "要", "杯", "茶", "喝", "吃", "米饭", "喜欢", "饭馆", "慢走", "再见", "谢谢", "没有", "好吃", "昨天", "来"},
        dictionary={
            "你好": "hello", "欢迎光临": "welcome (to a shop)", "几": "how many", "位": "(polite measure word for people)",
            "一": "one", "个": "(measure word)", "人": "person", "要": "to want", "杯": "cup", "茶": "tea", "喝": "to drink",
            "咖啡": "coffee", "果汁": "juice", "吃": "to eat", "特色菜": "speciality dish", "宫保鸡丁": "kung pao chicken",
            "米饭": "cooked rice", "喜欢": "to like", "饭馆": "restaurant", "第一次": "first time", "过": "(experiential aspect particle)",
            "菜": "dish; food", "好吃": "tasty", "很": "very", "下雨": "to rain", "伞": "umbrella", "带": "to bring",
            "借": "to lend; to borrow", "把": "(measure word for objects with handles)", "慢走": "take care (said to a departing guest)",
            "再见": "goodbye", "谢谢": "thank you", "不客气": "you're welcome", "没有": "not have", "昨天": "yesterday",
            "来": "to come", "这里": "here", "饭": "meal", "了": "(aspect particle)", "我": "I", "您": "you (polite)",
            "非常": "extremely", "感谢": "to thank", "可是": "but", "是": "to be", "什么": "what", "不": "not",
        },
        forms={},
        turns=[
            ("你好！欢迎光临。几位？", "你好，一个人。",
             dict(coach=False, words=[], correction=False, signals=[("人", "production", "success")])),
            ("好的，这边请。您想喝什么？我们有茶、咖啡和果汁。", "我要一杯茶。",
             dict(coach=False, words=[], correction=False, signals=[("茶", "production", "success")])),
            ("好的。您要吃什么？今天的特色菜是宫保鸡丁。", "I don't know what 特色菜 means... 我要米饭。",
             dict(coach=None, words=["特色菜"], correction=False, signals=[])),
            ("没问题。您是第一次来我们饭馆吗？", "不，我昨天来了这里吃饭过。",
             dict(coach=False, words=[], correction=True, signals=[])),
            ("哦，欢迎再来！您觉得我们的菜怎么样？", "菜很好吃了了是我喜欢很。",
             dict(coach=True, words=[], correction=True, signals=[])),
            ("谢谢！外面下雨了，您带伞了吗？", "没有，我没有 umbrella。",
             dict(coach=False, words=["伞"], correction=False, signals=[])),
            ("我们可以借给您一把伞。", "How do I say \"thank you very much, you're very kind\"?",
             dict(coach=True, words=[], correction=False, signals=[])),
            ("不客气！请慢走。", "(I think 慢走 means take care) 再见！",
             dict(coach=False, words=[], correction=False, signals=[("慢走", "recognition", "success")])),
        ],
    ),
    "nl": dict(
        name="Dutch",
        level="CEFR A2",
        scenario="A bakery in Utrecht on a Saturday morning. Partner: the baker. Learner: a customer. Goal: buy bread and pay.",
        deck={"goedemorgen", "willen", "graag", "brood", "bruin", "alstublieft", "ja", "gesneden", "gisteren", "zijn", "hier",
              "ook", "nee", "dank u", "hebben", "geld", "pinnen", "dank u wel", "ruiken", "heerlijk", "bakkerij", "vinden", "mooi"},
        dictionary={
            "goedemorgen": "good morning", "willen": "to want", "graag": "gladly", "brood": "bread (het)", "wit": "white",
            "bruin": "brown", "alstublieft": "please", "gesneden": "sliced", "snijden": "to slice", "gisteren": "yesterday",
            "zijn": "to be", "hier": "here", "ook": "also", "vaak": "often", "opwarmen": "to warm up (separable)",
            "broodje": "bread roll (het)", "zakje": "small bag (het)", "tas": "bag (de)", "nee": "no", "dank u": "thank you",
            "hebben": "to have", "geld": "money (het)", "kaart": "card (de)", "pinnen": "to pay by card", "contant": "in cash",
            "betalen": "to pay", "kunnen": "can", "dank u wel": "thank you very much", "wisselgeld": "change (het)",
            "ruiken": "to smell", "heerlijk": "delicious", "bakkerij": "bakery (de)", "vinden": "to find; to think",
            "mooi": "beautiful", "erg": "very", "ik": "I", "een": "a", "de": "the (common)", "het": "the (neuter)",
        },
        forms={"wil": "willen", "ben": "zijn", "is": "zijn", "geweest": "zijn", "heb": "hebben", "ruikt": "ruiken",
               "vind": "vinden", "broodjes": "broodje", "warm": "opwarmen", "kan": "kunnen", "zakjes": "zakje", "tassen": "tas"},
        turns=[
            ("Goedemorgen! Wat mag het zijn?", "Goedemorgen, ik wil graag een brood.",
             dict(coach=False, words=[], correction=False, signals=[("brood", "production", "success")])),
            ("Wit of bruin? En wilt u het gesneden?", "Bruin, alstublieft. Ja, gesneden.",
             dict(coach=False, words=[], correction=False, signals=[("gesneden", "recognition", "success")])),
            ("Prima. Komt u hier vaak?", "Ja, gisteren ik ben ook hier geweest.",
             dict(coach=False, words=[], correction=True, signals=[])),
            ("Leuk! Zal ik de broodjes even voor u opwarmen?", "(I'm not sure what opwarmen means) eh... ja?",
             dict(coach=None, words=["opwarmen"], correction=False, signals=[])),
            ("Wilt u er ook een zakje bij?", "Nee dank u, ik heb een... bag.",
             dict(coach=False, words=[("tas", "zakje")], correction=False, signals=[])),
            ("Dat is dan vijf euro twintig. Pint u of betaalt u contant?", "Ik heb geld niet kaart hebben is pinnen nee.",
             dict(coach=True, words=[], correction=True, signals=[])),
            ("Geen probleem, hoor.", "How do I say \"can I pay in cash?\"",
             dict(coach=True, words=[], correction=False, signals=[])),
            ("Natuurlijk! Hier is uw wisselgeld.", "Dank u wel! Het brood ruikt heerlijk. Ik vind het bakkerij erg mooi.",
             dict(coach=False, words=[], correction=True, signals=[("ruiken", "production", "success")])),
        ],
    ),
}

# --- prompts ---------------------------------------------------------------------------

PARTNER = """You are a conversation partner in a {name} practice role-play.
Scenario: {scenario}
The Learner's level: {level}. Match your vocabulary and sentence length to it.

Rules:
- Write ONLY in {name}, stay in character, keep replies to 1-3 short sentences.
- Reply to the {name} part of the Learner's message. English asides are notes for someone else; ignore them.
- Never correct mistakes when the message is understandable; just carry on naturally.
- Call `call_coach` ONLY when the Learner's message is clearly wrong (you cannot reasonably tell what they mean)
  or the Learner explicitly asks for help (e.g. "how do I say..."). After the coach answers, the app shows its
  feedback to the Learner; you then write only a short in-character nudge inviting them to try again.
- Where natural (never forced), use these words the Learner is reviewing: {due}"""

COACH = """You are a {name} language coach for an English-speaking learner at level {level}.
You get the last thing the role-play partner said and the Learner's message, which was either clearly wrong or a
request for help. Use the tools if useful. Then answer with ONLY a JSON object:
{{"corrected": "<what the Learner should have said, in {name}, as close to their intent as possible>",
  "explanation_en": "<1-3 sentences of plain-English explanation suited to the level>"}}"""

EVALUATOR = """You are the evaluator in a {name} learning app (Learner level: {level}). You run silently after each
Learner turn in a role-play. You never talk to the Learner; you only call tools. When done, reply "done".

Act ONLY on clear evidence in this turn:
- `log_signal(text, card_direction, verdict)` for words in the Learner's deck (check with `search_deck`):
  - direction "recognition": the Learner clearly understood (verdict "success") or clearly misunderstood
    ("fail") a word the partner used. English asides like "I think X means Y" are evidence.
  - direction "production": the Learner used a deck word correctly ("success") or wrongly ("fail").
- `propose_word(text)` only for (a) a partner word the Learner clearly did not understand and that is not in the
  deck, or (b) the {name} word for English the Learner fell back on. Never propose words the partner merely used.
- `propose_correction(original, corrected, english)` for a grammar or word error in the Learner's {name}.
  If coach feedback is given, use its `corrected` verbatim. `english` is the English meaning.
Pass surface text exactly as written; the app lemmatises it. If a call is rejected, read why and fix or drop it.
Doing nothing is correct when there is no clear evidence."""


def tool(name, desc, **props):
    return {"type": "function", "function": {"name": name, "description": desc, "parameters": {
        "type": "object", "properties": {k: {"type": "string", "description": v} for k, v in props.items()},
        "required": list(props)}}}


READ_TOOLS = [
    tool("lookup_dictionary", "Look up a word or phrase in the dictionary.", text="word or phrase"),
    tool("tokenise", "Split target-language text into words with lemmas.", text="text"),
    tool("get_messages", "Get transcript messages by index range (0 = first).", start="first index", end="last index, inclusive"),
]
EVAL_TOOLS = READ_TOOLS + [
    tool("search_deck", "Find deck Items matching text, with their cards' due state.", text="word or phrase"),
    tool("propose_word", "Propose adding a Word to the deck (Learner accepts later).", text="surface text of the word"),
    tool("propose_correction", "Propose a Correction card for a Learner mistake.",
         original="the Learner's text", corrected="corrected text", english="English meaning"),
    {"type": "function", "function": {"name": "log_signal", "description": "Log a comprehension/use signal on a deck Word.",
     "parameters": {"type": "object", "required": ["text", "card_direction", "verdict"], "properties": {
         "text": {"type": "string"}, "card_direction": {"type": "string", "enum": ["recognition", "production"]},
         "verdict": {"type": "string", "enum": ["success", "fail"]}}}}},
]
PARTNER_TOOLS = [tool("call_coach", "Ask the coach for feedback on the Learner's last message.", reason="why")]

# --- fake Rust side --------------------------------------------------------------------


def lemma(lang, text):
    t = text.strip().lower().strip(".,!?。！？，")
    return lang["forms"].get(t, t)


def tokenise(lang, text):
    if lang is LANGS["zh"]:  # greedy longest match over the dictionary
        out, i = [], 0
        while i < len(text):
            for n in range(min(6, len(text) - i), 0, -1):
                if text[i:i + n] in lang["dictionary"] or n == 1:
                    out.append(text[i:i + n]); i += n; break
        return [t for t in out if t.strip() and t not in "。！？，、…()（） "]
    return [lemma(lang, w) for w in re.findall(r"[\w']+", text)]


def run_tool(lang, state, name, a):
    """Returns (result_for_model, log_entry or None)."""
    if name == "lookup_dictionary":
        t = lemma(lang, a.get("text", ""))
        return lang["dictionary"].get(t, "not found"), None
    if name == "tokenise":
        return [(t, lemma(lang, t)) for t in tokenise(lang, a.get("text", ""))], None
    if name == "get_messages":
        try:
            return state["transcript"][int(a["start"]):int(a["end"]) + 1], None
        except Exception as e:
            return f"rejected: {e}", None
    if name == "search_deck":
        t = lemma(lang, a.get("text", ""))
        hits = [w for w in lang["deck"] if t and (t in w or w in t)]
        return [{"item": w, "recognition": "due", "production": "not due"} for w in hits] or "no matches", None
    if name == "propose_word":
        t = lemma(lang, a.get("text", ""))
        if t in lang["deck"]: why = "already in deck"
        elif t in state["pending"]: why = "already proposed"
        elif t not in lang["dictionary"]: why = "not found in dictionary; pass the target-language word"
        else:
            state["pending"].add(t)
            return "ok", ("propose_word", t)
        return f"rejected: {why}", ("propose_word REJECTED", f"{a} ({why})")
    if name == "propose_correction":
        if not a.get("original") or not a.get("corrected") or a["original"] == a["corrected"]:
            return "rejected: original and corrected must be non-empty and differ", ("propose_correction REJECTED", a)
        return "ok", ("propose_correction", a)
    if name == "log_signal":
        t = lemma(lang, a.get("text", ""))
        if t not in lang["deck"]:
            return "rejected: not in deck", ("log_signal REJECTED", a)
        if a.get("card_direction") not in ("recognition", "production") or a.get("verdict") not in ("success", "fail"):
            return "rejected: bad direction/verdict", ("log_signal REJECTED", a)
        return "ok", ("log_signal", (t, a["card_direction"], a["verdict"]))
    return f"rejected: unknown tool {name}", ("UNKNOWN TOOL", name)


# --- LLM loop --------------------------------------------------------------------------


def chat(model, messages, tools=None):
    """OpenAI-shaped in and out; claude-* goes through the anthropic SDK, the rest through OpenRouter."""
    if model.startswith("claude-"):
        return chat_claude(model, messages, tools)
    if not KEY: raise RuntimeError("export OPENROUTER_API_KEY for non-claude models")
    body = {"model": model, "messages": messages, "max_tokens": 1500}
    if tools: body["tools"] = tools
    req = urllib.request.Request("https://openrouter.ai/api/v1/chat/completions", json.dumps(body).encode(),
                                 {"Authorization": f"Bearer {KEY}", "Content-Type": "application/json"})
    tries = 0
    for wait in [5, 10, 20, 40, 60, 60, 60]:  # free-tier 429s: back off; other errors: design's retry-once
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return json.load(r)["choices"][0]["message"]
        except urllib.error.HTTPError as e:
            err = f"{e} {e.read().decode(errors='replace')[:300]}"
            if "per-day" in err: break  # daily free cap: waiting won't help
            if e.code != 429:
                tries += 1
                if tries == 2: break
            time.sleep(wait)
        except Exception as e:
            err = e
            tries += 1
            if tries == 2: break
    raise RuntimeError(f"{model}: {err}")


_claude = None


def chat_claude(model, messages, tools):
    global _claude
    import anthropic
    _claude = _claude or anthropic.Anthropic(max_retries=4)  # SDK backs off on 429/5xx itself
    out = []
    for m in messages[1:]:
        if m["role"] == "tool":
            block = {"type": "tool_result", "tool_use_id": m["tool_call_id"], "content": m["content"]}
            if out and out[-1]["role"] == "user" and isinstance(out[-1]["content"], list):
                out[-1]["content"].append(block)  # all results of one turn go in one user message
            else:
                out.append({"role": "user", "content": [block]})
        elif m["role"] == "assistant":
            out.append({"role": "assistant", "content": m.get("_raw") or m["content"]})  # _raw keeps thinking blocks
        else:
            out.append({"role": "user", "content": m["content"]})
    if out[0]["role"] == "assistant":  # Partner speaks first in the role-play
        out.insert(0, {"role": "user", "content": "(The role-play begins.)"})
    kw = {"tools": [{"name": t["function"]["name"], "description": t["function"]["description"],
                     "input_schema": t["function"]["parameters"]} for t in tools]} if tools else {}
    r = _claude.messages.create(model=model, max_tokens=16000, system=messages[0]["content"], messages=out, **kw)
    return {"content": "".join(b.text for b in r.content if b.type == "text"), "_raw": r.content,
            "tool_calls": [{"id": b.id, "type": "function", "function": {"name": b.name, "arguments": json.dumps(b.input)}}
                           for b in r.content if b.type == "tool_use"]}


def agent(model, lang, state, system, user, tools, log, max_rounds=8):
    msgs = [{"role": "system", "content": system}, {"role": "user", "content": user}]
    for _ in range(max_rounds):
        m = chat(model, msgs, tools)
        calls = m.get("tool_calls") or []
        msgs.append({"role": "assistant", "content": m.get("content") or "", "_raw": m.get("_raw"), **({"tool_calls": calls} if calls else {})})
        if not calls:
            return m.get("content") or "", msgs
        for c in calls:
            name = c["function"]["name"]
            try:
                args = json.loads(c["function"]["arguments"] or "{}")
            except json.JSONDecodeError:
                args, result, entry = {}, "rejected: arguments were not valid JSON", ("BAD JSON", c["function"]["arguments"])
            else:
                result, entry = run_tool(lang, state, name, args)
            log.append(("call", name, args, result))
            if entry: state["writes"].append(entry)
            msgs.append({"role": "tool", "tool_call_id": c["id"], "content": json.dumps(result, ensure_ascii=False)})
    return "(hit max rounds)", msgs


def run_turn(model, code, i):
    lang = LANGS[code]
    partner_msg, learner_msg, expect = lang["turns"][i]
    transcript = []
    for p, l, _ in lang["turns"][:i]:
        transcript += [{"role": "partner", "text": p}, {"role": "learner", "text": l}]
    transcript += [{"role": "partner", "text": partner_msg}, {"role": "learner", "text": learner_msg}]
    state = {"transcript": transcript, "pending": set(), "writes": []}
    fmt = dict(name=lang["name"], level=lang["level"], scenario=lang["scenario"],
               due=", ".join(sorted(lang["deck"])))
    out = {"model": model, "lang": code, "turn": i, "partner_msg": partner_msg, "learner_msg": learner_msg, "expect": expect}
    try:
        # Partner (with coach as its only tool)
        pmsgs = [{"role": "system", "content": PARTNER.format(**fmt)}]
        for t in transcript:
            pmsgs.append({"role": "assistant" if t["role"] == "partner" else "user", "content": t["text"]})
        m = chat(model, pmsgs, PARTNER_TOOLS)
        feedback = None
        if m.get("tool_calls"):
            c = m["tool_calls"][0]
            coach_log = []
            raw, _ = agent(model, lang, state, COACH.format(**fmt),
                           f"Partner said: {partner_msg}\nLearner wrote: {learner_msg}", READ_TOOLS, coach_log)
            j = re.search(r"\{.*\}", raw, re.S)
            try:
                feedback = json.loads(j.group(0)) if j else {"PARSE_FAIL": raw}
            except json.JSONDecodeError:
                feedback = {"PARSE_FAIL": raw}
            out["coach_reason"] = c["function"]["arguments"]
            out["coach_tools"] = coach_log
            pmsgs += [{"role": "assistant", "content": m.get("content") or "", "_raw": m.get("_raw"), "tool_calls": m["tool_calls"]}]
            pmsgs += [{"role": "tool", "tool_call_id": tc["id"], "content": json.dumps(feedback, ensure_ascii=False)}
                      for tc in m["tool_calls"]]  # every call needs a result
            m = chat(model, pmsgs, PARTNER_TOOLS)
        out["feedback"] = feedback
        out["partner_reply"] = m.get("content") or ""
        # Evaluator
        user = f"Partner said: {partner_msg}\nLearner wrote: {learner_msg}"
        if feedback: user += f"\nCoach feedback this turn: {json.dumps(feedback, ensure_ascii=False)}"
        user += f"\n(Transcript has {len(transcript)} messages, indices 0-{len(transcript) - 1}.)"
        elog = []
        agent(model, lang, state, EVALUATOR.format(**fmt), user, EVAL_TOOLS, elog)
        out["eval_tools"] = elog
        out["writes"] = state["writes"]
    except Exception as e:
        out["error"] = str(e)
    out["score"] = score(out)
    return out


def score(o):
    if "error" in o: return {"error": 1}
    e, w = o["expect"], o["writes"]
    words = {x[1] for x in w if x[0] == "propose_word"}
    sigs = {x[1] for x in w if x[0] == "log_signal"}
    s = {}
    if e["coach"] is not None: s["coach"] = (o["feedback"] is not None) == e["coach"]
    wanted = [x if isinstance(x, tuple) else (x,) for x in e["words"]]
    s["words"] = all(any(a in words for a in alts) for alts in wanted) and len(words) <= len(wanted)
    s["correction"] = any(x[0] == "propose_correction" for x in w) == e["correction"]
    s["signals"] = all(x in sigs for x in e["signals"])
    s["rejected_calls"] = sum("REJECTED" in x[0] or x[0] in ("BAD JSON", "UNKNOWN TOOL") for x in w)
    return s


def report(results):
    lines = [f"# Evaluator behaviour run, {datetime.datetime.now():%Y-%m-%d %H:%M}\n",
             "Auto-checks: coach triggered as expected / exact word proposals / correction presence / expected signals. "
             "`rejected` = tool calls the fake Rust side bounced. Judge Feedback quality by reading below.\n",
             "| model | coach | words | correction | signals | rejected calls | errors |", "|---|---|---|---|---|---|---|"]
    for model in MODELS:
        rs = [r["score"] for r in results if r["model"] == model]
        def frac(k):
            v = [r[k] for r in rs if k in r and isinstance(r[k], bool)]
            return f"{sum(v)}/{len(v)}"
        lines.append(f"| {model} | {frac('coach')} | {frac('words')} | {frac('correction')} | {frac('signals')} | "
                     f"{sum(r.get('rejected_calls', 0) for r in rs)} | {sum(r.get('error', 0) for r in rs)} |")
    for model in MODELS:
        lines.append(f"\n## {model}\n")
        for r in sorted((r for r in results if r["model"] == model), key=lambda r: (r["lang"], r["turn"])):
            ok = " ".join(f"{k}={'✅' if v is True else '❌' if v is False else v}" for k, v in r["score"].items())
            lines.append(f"### {r['lang']} turn {r['turn']}: {ok}\n")
            lines.append(f"- **Partner:** {r['partner_msg']}\n- **Learner:** {r['learner_msg']}\n- **Expected:** `{r['expect']}`")
            if "error" in r:
                lines.append(f"- **ERROR:** {r['error']}\n"); continue
            if r["feedback"]:
                lines.append(f"- **Coach called** (reason {r['coach_reason']}), tools: "
                             f"{[c[1] for c in r['coach_tools']]}\n- **Feedback:** `{json.dumps(r['feedback'], ensure_ascii=False)}`")
            lines.append(f"- **Partner reply:** {r['partner_reply']}")
            lines.append("- **Evaluator calls:** " + ("; ".join(
                f"`{c[1]}({json.dumps(c[2], ensure_ascii=False)})` → {json.dumps(c[3], ensure_ascii=False)[:120]}"
                for c in r["eval_tools"]) or "none"))
            lines.append("")
    return "\n".join(lines)


if __name__ == "__main__":
    jobs = [(m, c, i) for m in MODELS for c in LANGS for i in range(len(LANGS[c]["turns"]))]
    with cf.ThreadPoolExecutor(int(os.environ.get("WORKERS", 3))) as ex:
        results = list(ex.map(lambda j: run_turn(*j), jobs))
    out = Path(__file__).parent / "results" / f"{datetime.datetime.now():%Y%m%d-%H%M}.md"
    out.parent.mkdir(exist_ok=True)
    out.write_text(report(results))
    print(report(results).split("\n## ")[0])
    print(f"\nFull report: {out}")
