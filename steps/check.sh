cd "$HOME/litetray-history"; for r in old new; do echo "$r commits $(git -C $r rev-list --all --count) tags $(git -C $r tag | wc -l) branches $(git -C $r branch | wc -l) private $(git -C $r log --all --format='%ae %ce' | grep -ciE '@(gmail|stu)\.')"; done
git init -q --bare --ref-format=reftable standin; git -C old push -q ../standin --all; git -C old push -q ../standin --tags
git -C new push -q --force ../standin --all && git -C new push -q --force ../standin --tags
echo "stand-in private $( { git -C standin log --all --format='%ae %ce'; git -C standin for-each-ref --format='%(taggeremail)'; } | grep -ciE '@(gmail|stu)\.') tags $(git -C standin tag | wc -l)"
