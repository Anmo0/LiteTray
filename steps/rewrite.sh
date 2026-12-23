cd "$HOME" && mkdir litetray-history && cd litetray-history && set -o pipefail &&
git clone --bare https://github.com/Anmo0/LiteTray.git old &&
git init --bare --ref-format=reftable new &&
git -C old fast-export --all --signed-tags=strip --reencode=no | sed -b -E '/^(author|committer|tagger) /s/<[^<>]*@(gmail|stu)\.[^<>]*>/<264716838+Anmo0@users.noreply.github.com>/' | git -C new fast-import --quiet &&
[ "$( { git -C new log --all --format='%ae %ce'; git -C new for-each-ref --format='%(taggeremail)'; } | grep -ciE '@(gmail|stu)\.')" = 0 ] &&
diff <(git -C old for-each-ref --format='%(refname) %(tree)%(*tree)') <(git -C new for-each-ref --format='%(refname) %(tree)%(*tree)') &&
echo READY
