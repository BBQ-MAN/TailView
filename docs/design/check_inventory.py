"""전수 목록(feature-inventory.md)의 항목 ID(#A1…)가 milestones.md에 모두 있는지 본다. 빠진 ID를 출력한다."""
import re

inv = open("docs/feature-notes/feature-inventory.md", encoding="utf-8").read()
ms = open("docs/design/milestones.md", encoding="utf-8").read()
area, ids = None, []
for line in inv.splitlines():
    m = re.match(r"## ([A-N])\.", line)
    if m:
        area = m.group(1)
        continue
    if line.startswith("## "):
        area = None
    m = re.match(r"(\d+)\. ", line)
    if area and m:
        ids.append(f"#{area}{m.group(1)}")
missing = [i for i in ids if not re.search(re.escape(i) + r"(?!\d)", ms)]
print(f"항목 {len(ids)}개, 빠진 것: {missing}")
