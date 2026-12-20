# Made up for the tests of ea: the tests' stand-in Rscript runs this file with sh.
# EA_TEST_MAKE: near (b's mean off by 5e-9), verdict (H2 refuted), skip (means.csv not written),
#   new (out/extra.csv as well), fail (nothing written, exit 7), killed (ea killed, nothing written),
#   longfail (30 lines of output, nothing written, exit 7), cachefail (says a cache file and a temporary
#   file it could not open, exit 7), legend (the legend of figures/means.png moved), nofigure
#   (figures/parts.png not drawn).
# The figures are made-up text in files named .png: only their bytes are compared.
# EA_TEST_SEEN, when set, names a file that gets the EA_CACHE this run was given.
set -e
here=cases/2026-03-01-fan-hum
[ "$EA_TEST_MAKE" = fail ] && { echo "== made-up failure"; exit 7; }
[ "$EA_TEST_MAKE" = killed ] && { kill -KILL "$PPID"; exit 0; }
[ "$EA_TEST_MAKE" = cachefail ] && { echo "cannot open file $EA_CACHE/x.rds"; echo "temporary file $TMPDIR/Rtmp1/y"; exit 7; }
[ "$EA_TEST_MAKE" = longfail ] && { i=1; while [ $i -le 30 ]; do echo "== line $i"; i=$((i + 1)); done; exit 7; }
[ -n "$EA_TEST_SEEN" ] && printf '%s' "$EA_CACHE" > "$EA_TEST_SEEN"
echo "== made-up step"
mkdir -p "$here/out/parts" "$here/figures"
b=3.25; [ "$EA_TEST_MAKE" = near ] && b=3.250000005
h2=cannot_tell; [ "$EA_TEST_MAKE" = verdict ] && h2=refuted
printf 'hypothesis,verdict,deciding_number,deciding_text\nH1,supported,0.25,a made-up rise of 0.25\n' > "$here/out/verdict-H1.csv"
printf 'hypothesis,verdict,deciding_number,deciding_text\nH2,%s,3,"3 changes, too few to compare"\n' "$h2" > "$here/out/verdict-H2.csv"
[ "$EA_TEST_MAKE" = skip ] || printf 'part,mean,sd\na,12.5,0.75\nb,%s,0.5\n' "$b" > "$here/out/means.csv"
printf 'part,count\nb,40\n' > "$here/out/parts/b.csv"
printf 'made-up notes\n' > "$here/out/notes.txt"
[ "$EA_TEST_MAKE" = new ] && printf 'x\n1\n' > "$here/out/extra.csv"
legend=right; [ "$EA_TEST_MAKE" = legend ] && legend=left
printf 'made-up figure: means by part, legend on the %s\n' "$legend" > "$here/figures/means.png"
[ "$EA_TEST_MAKE" = nofigure ] || printf 'made-up figure: counts by part\n' > "$here/figures/parts.png"
printf 'R version 4.5.0 (2025-04-11)\nmade-up session\n' > "$here/out/session-info.txt"
touch "$here/case.json"
