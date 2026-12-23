cd "$HOME"
git clone --bare https://github.com/Anmo0/LiteTray.git litetray-old
git init --bare --ref-format=reftable litetray-new
git -C litetray-old fast-export --all --signed-tags=strip --reencode=no | sed -b -E '/^(author|committer|tagger) /s/<[^<>]*@(gmail|stu)\.[^<>]*>/<264716838+Anmo0@users.noreply.github.com>/' | git -C litetray-new fast-import --quiet
git -C litetray-new log --all --format='%ae %ce' | grep -ciE '@(gmail|stu)\.'
diff <(git -C litetray-old for-each-ref --format='%(refname) %(tree)%(*tree)') <(git -C litetray-new for-each-ref --format='%(refname) %(tree)%(*tree)') && echo SAME
