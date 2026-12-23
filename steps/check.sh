cd "$HOME"; git --version
echo "commits $(git -C litetray-old rev-list --all --count) $(git -C litetray-new rev-list --all --count)"
echo "emails before $(git -C litetray-old log --all --format='%ae %ce' | grep -ciE '@(gmail|stu)\.')"
git clone -q --bare litetray-old standin.git
git -C litetray-new push -q --force ../standin.git --all; git -C litetray-new push -q --force ../standin.git --tags
echo "after push $(git -C standin.git log --all --format='%ae %ce' | grep -ciE '@(gmail|stu)\.')"
echo "taggers $(git -C standin.git for-each-ref refs/tags --format='%(taggeremail)' | grep -ciE '@(gmail|stu)\.')"
git -C litetray-new fsck --full 2>&1 | tail -3
