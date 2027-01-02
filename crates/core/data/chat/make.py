"""Makes the tables `layout_guess.rs` reads: how likely letters and words are in English and in Arabic chat.

    python make.py en_50k.txt ar_50k.txt

The two lists are FrequencyWords' of 2018 (github.com/hermitdave/FrequencyWords, from OpenSubtitles, CC BY-SA 4.0).
english.txt and arabic.txt beside this are LiteTray's own: what people write in game chat and films don't say.

*.tri: for two letters and the next one, -ln(probability) * 16 in a byte. 0 is a word's start or end, then the letters
in the order below, then any other sign. *.words: words likelier than their letters say, each with the same cost."""
import collections, math, os, re, sys
here = os.path.dirname(os.path.abspath(__file__))
EN, AR = "abcdefghijklmnopqrstuvwxyz'", "ءابةتثجحخدذرزسشصضطظعغفقكلمنهويىئؤ"
WORD = 0.5  # the share of the word list; the letters have the rest
plain = lambda w: "".join("ا" if c in "أإآٱ" else c for c in w.lower() if not ("\u064b" <= c <= "\u065f" or c in "ـ\u0670"))
squeeze = lambda w: re.sub(r"(..)\1{2,}", r"\1\1", re.sub(r"(.)\1{2,}", r"\1\1", w))
KEYS = dict(zip("`qwertyuiop[]asdfghjkl;'zxcvbnm,./", "ذ ض ص ث ق ف غ ع ه خ ح ج د ش س ي ب ل ا ت ن م ك ط ئ ء ؤ ر لا ى ة و ز ظ".split()))

def own(name):
    parts = re.split(r"# \w+\n", open(f"{here}/{name}.txt", encoding="utf-8").read())[1:]
    return [[squeeze(plain(w)) for w in p.split()] for p in parts]

def counts(path, letters, lists):
    c = collections.Counter()
    for line in open(path, encoding="utf-8"):
        w, n = line.split()
        w = plain(w)
        if w and all(x in letters for x in w):
            c[w] += int(n)
    for words, share in zip(lists, (5e-3, 1e-3, 1.5e-5)):
        for w in words:
            c[w] = max(c[w], int(c.total() * share))
    return c

def drop(c, words, keep, typed):
    """What a common chat word looks like on the other layout isn't a word there, whatever the films' list says."""
    for w in words:
        x = plain(typed(w))
        if x not in keep and 0 < c[x] < c.total() * 2e-4:
            del c[x]

def write(name, letters, c):
    at = {x: i + 1 for i, x in enumerate(letters)}
    k = len(letters) + 2
    t1, t2, t3, c1, c2 = (collections.Counter() for _ in range(5))
    for w, n in c.items():
        n **= 0.8
        q = [0, 0] + [at.get(x, k - 1) for x in w] + [0]
        for a, b, d in zip(q, q[1:], q[2:]):
            t3[a, b, d] += n; c2[a, b] += n; t2[b, d] += n; c1[b] += n; t1[d] += n
    u = sum(t1.values()); m = u / 1e5
    def cost(a, b, d):
        p = (t1[d] + .5 * m) / (u + .5 * m * k)
        p = (t2[b, d] + 5 * m * p) / (c1[b] + 5 * m)
        return min(255, round(-16 * math.log((t3[a, b, d] + 3 * m * p) / (c2[a, b] + 3 * m))))
    tri = bytes(cost(a, b, d) for a in range(k) for b in range(k) for d in range(k))
    open(f"{here}/{name}.tri", "wb").write(tri)
    def letters_cost(w):
        a = b = r = 0
        for x in [at.get(y, k - 1) for y in w] + [0]:
            r += tri[(a * k + b) * k + x]; a, b = b, x
        return r - 16 * math.log(1 - WORD)
    total = c.total()
    words = {w: round(-16 * math.log(WORD * n / total)) for w, n in c.most_common(1500 + 2000)}
    lines = sorted(f"{w} {n}" for w, n in words.items() if n < letters_cost(w) - 8)
    open(f"{here}/{name}.words", "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
    print(name, len(lines), "words", k, "signs")

ours_en, ours_ar = own("english"), own("arabic")
en, ar = counts(sys.argv[1], EN, ours_en), counts(sys.argv[2], AR, ours_ar)
back = {v: k for k, v in KEYS.items()}
drop(ar, ours_en[0] + ours_en[1], set(sum(ours_ar, [])), lambda w: "".join(KEYS.get(x, x) for x in w))
drop(en, ours_ar[1], set(sum(ours_en, [])), lambda w: "".join(back.get(x, x) for x in w))
write("en", EN, en)
write("ar", AR, ar)
