# v1 leaves out taskbar transparency and memory cleaning

TranslucentTB and PC Manager are not absorbed into LiteTray. Taskbar transparency needs code injected into explorer.exe, which has broken on Insider builds (the owner runs 26300) and crashed Explorer on 24H2, so TranslucentTB keeps running on its own. PC Manager's memory "boost" uses undocumented memory-list purges that mostly move data back to disk and can cause stutter, and needs admin rights; the owner chose to keep PC Manager rather than rebuild it.
