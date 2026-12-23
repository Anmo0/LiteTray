cd "$HOME"; git --version
echo "commits $(git -C litetray-old rev-list --all --count) $(git -C litetray-new rev-list --all --count)"
echo "emails before $(git -C litetray-old log --all --format='%ae %ce' | grep -ciE '@(gmail|stu)\.')"
git init -q --bare --ref-format=reftable standin.git; git -C litetray-old push -q ../standin.git --all; git -C litetray-old push -q ../standin.git --tags
git -C litetray-new push -q --force ../standin.git --all; git -C litetray-new push -q --force ../standin.git --tags
echo "after push $(git -C standin.git log --all --format='%ae %ce' | grep -ciE '@(gmail|stu)\.')"
echo "taggers $(git -C standin.git for-each-ref refs/tags --format='%(taggeremail)' | grep -ciE '@(gmail|stu)\.')"
git -C litetray-new fsck --full 2>&1 | tail -3
echo "tags on the stand-in: $(git -C standin.git tag | wc -l), V1.5.6 and v1.5.6: $(git -C standin.git tag | grep -ic "^v1.5.6$")"; for t in V1.5.6 v1.5.6; do git -C standin.git log -1 --format="%h %ae" $t; done
