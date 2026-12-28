"""Generate replay expectations by running the pinned C++ sampler, not the Lua port."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

source = Path(sys.argv[1]).resolve()
expected = "8a573fb04c905761c93d4f35ca70fadcbcff2303"
assert subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip() == expected
with tempfile.TemporaryDirectory() as tmp:
    cpp = Path(tmp) / "replay.cpp"
    cpp.write_text('''#include <iostream>
#include <iomanip>
#include "rClassicMenuReplay.h"
int main() {
  std::cout << std::setprecision(17) << "[";
  bool first = true;
  for (double t : {0.05, 1.16887, 6.0, 20.0, 20.5108, 35.5, 36.0, 38.8}) {
    rclReplay::Frame f; f.Build(t); double length = 0;
    for (size_t i=0; i<f.segmentCount; ++i) length += std::abs(f.segments[i].a.x-f.segments[i].b.x)+std::abs(f.segments[i].a.y-f.segments[i].b.y);
    if (!first) std::cout << ","; first=false;
    std::cout << "{\\"time\\":" << t << ",\\"segments\\":" << f.segmentCount << ",\\"length\\":" << length << ",\\"radius\\":" << f.radius << ",\\"alpha\\":" << f.alpha << ",\\"heads\\":[";
    for (size_t i=0; i<f.headCount; ++i) { if(i)std::cout<<","; std::cout<<"["<<f.heads[i].point.x<<","<<f.heads[i].point.y<<"]"; }
    std::cout << "]}";
  }
  std::cout << "]";
}''')
    exe = Path(tmp) / "replay"
    subprocess.run(["g++", "-std=c++17", "-O2", "-I" + str(source / "src/render"), str(cpp), "-o", str(exe)], check=True)
    data = json.loads(subprocess.check_output([str(exe)]))
target = Path(__file__).resolve().parent / "testdata/competitive-replay.json"
target.parent.mkdir(exist_ok=True)
target.write_text(json.dumps({"source": expected, "samples": data}, indent=2) + "\n")
