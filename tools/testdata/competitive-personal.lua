-- Test-only fixtures adapted from native/classic-ui/tests/personal_protocol.cpp.
local fixture = "RCLHUB1\nidentity\tPlayer\tplayer%40forums\n" ..
 "rating\ttst\tready\tGold%20II\t1200\trp\t42\t15\tgold\n" ..
 "rating\tsumobar\tready\tunranked\t\trp\t\t\t\n" ..
 "rating\tfortress\tunavailable\n" ..
 "history\ttst\tready\nhistory\tsumobar\tready\nhistory\tfortress\tunsupported\n" ..
 "match\ttst\tm1\t2026-12-07\t1\t200\t0\tFrankfurt\tGold%20II\n" ..
 "identity_extra\tGB\t2026\nstats\ttst\tgold\tGB\t1.25\t0\t0\t10\t0\t2026-12-01\nform\ttst\t0,-8,14\nplaces\ttst\t0,2,4,4\nextra\ttst\tGold%20I\t100\nhonours\tready\t1\nhonour\tTST%2040\t2026-11-01\tTeam\ttst\n"
local board_fixture="RCLHUB1\nboard\ttst\t0\t11\t2026\nplayer\t1\tPlayer\tp\tGold\t50\t10\nstats\tp\tgold\tGB\t\t0\t0\t10\t0\t\nform\tp\t0,-8,14\n"
function test_protocol()
  local p=profile_data(wire(fixture))
  assert(p.slug=="player@forums" and p.ratings.sumobar.rating=="" and p.ratings.fortress.state=="unavailable")
  assert(p.stats.tst.wins=="0" and p.matches[1].delta=="0" and p.honours[1].series=="tst")
  local b=board_data(wire(board_fixture)) assert(b.players[1].stats.kd=="" and b.players[1].stats.winRate=="0")
  for _,bad in ipairs({"<html>offline</html>","RCLHUB1\nx\t%00\n","RCLHUB1\nx\t%0Ainjected\n","RCLHUB1\nx\t%qz\n",string.rep("x",131073)}) do assert(not pcall(wire,bad)) end
  for _,bad in ipairs({"nan","1extra","inf","1e30",""}) do assert(not pcall(number,bad)) end
  for _,bad in ipairs({"RCLHUB1\nidentity\tPlayer\tplayer\n",fixture.."identity\tOther\tother\n",fixture.."form\ttst\t0,nan\n",fixture.."places\ttst\t-1,2\n",fixture.."form\ttst\t0,\n"}) do assert(not pcall(function() profile_data(wire(bad)) end)) end
  for _,bad in ipairs({"RCLHUB1\nboard\ttst\t-1\t1\t2026\n","RCLHUB1\nboard\ttst\t0.5\t1\t2026\n","RCLHUB1\nboard\ttst\t0\t1\t2026\nform\tunknown\t1\n"}) do assert(not pcall(function() board_data(wire(bad)) end)) end
  assert(display("Ren\195\169")=="Ren\233")
end
function test_fixture(page)
  service.profile=profile_data(wire(fixture)) service.connected=true service.public=service.profile service.public_loading=false
  service.board=board_data(wire(board_fixture)) service.board_loading=false service.board_error="" previous_page=page
  if page=="anonymous" then service.profile=nil service.connected=false page="profile" end
  on_menu(page)
end
function test_full_board()
  local rows={"RCLHUB1\nboard\ttst\t0\t100\t2026\n"}
  for i=1,10 do
    local slug="fixture"..i
    rows[#rows+1]="player\t"..i.."\tFixture Player "..i.."\t"..slug.."\tGold II\t1200\t250\n"
    rows[#rows+1]="stats\t"..slug.."\tgold\tGB\t1.25\t50\t125\t125\t0\t2026-12-01\n"
    rows[#rows+1]="form\t"..slug.."\t0,-8,14,5,-4,3,-2,1,8,-7,6,2\nplaces\t"..slug.."\t40,30,20,10\n"
  end
  service.board=board_data(wire(table.concat(rows))) service.board_loading=false
  service.connected=false service.board_error="" previous_page="board_tst"
  on_menu("board_tst")
end
function test_auth()
  local old_web,old_credentials,old_refresh=web,credentials,menu.refresh
  local pending,opened,saved,revoked
  web={form=function(_,_,fn) pending=fn end,get=function(_,fn) fn(200,fixture) end,open=function(url) opened=url end,delete=function(_,fn) revoked=true fn(200) end}
  credentials={get=function() return saved end,put=function(_,v) saved=v return true end,remove=function() saved=nil return true end}
  menu.refresh=function() end
  service.connecting=false service.connected=false token=nil
  sign_in() local abandoned=pending cancel() abandoned(200,"RCLHUB1\nconnect\t"..string.rep("a",32).."\t"..string.rep("b",64).."\tAAAAAAAA\n") assert(not opened and not token)
  sign_in() pending(200,"RCLHUB1\nconnect\t"..string.rep("a",32).."\t"..string.rep("b",64).."\tAAAAAAAA\n") assert(opened and service.connecting and service.code=="AAAAAAAA")
  service.next_poll=-1 on_tick() pending(200,"RCLHUB1\nsession\t"..string.rep("c",64).."\n") assert(service.connected and saved and service.profile.slug=="player@forums")
  sign_out() assert(not service.connected and not saved and not token and revoked)
  web,credentials,menu.refresh=old_web,old_credentials,old_refresh
end
