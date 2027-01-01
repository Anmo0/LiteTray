git config user.name ci; git config user.email ci@localhost
rm -rf "shots/$1"; mkdir -p shots; cp -r out "shots/$1"
git add -f shots; git commit -qm "shots $1 [skip ci]"
for i in 1 2 3 4 5 6 7 8; do git pull -q --rebase origin tmp/glass-redesign && git push -q origin HEAD:tmp/glass-redesign && break; sleep $((RANDOM % 7 + 2)); done
