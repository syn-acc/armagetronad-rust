-- Appended only by the Rust tests; never included in the plugin package.
function test_ledger()
  local get_players, get_time, play = game.players, draw.time, sound.play
  local now, sounds = 10, 0
  local players = {{id=1,life=11,name='Ellis',own=true,colour='#FFFFFF'},
    {id=2,life=22,name='Other',own=false,colour='#FF0000'}}
  game.players=function() return players end
  draw.time=function() return now end
  sound.play=function() sounds=sounds+1 end
  on_session_end()
  -- A notice alone never changes K/D; chat and partial notices cannot credit it.
  on_line('Ellis: Ellis core dumped Other for 3 points.')
  on_line('Ellis core dumped Other for 3 points. extra')
  on_death('Other',false,2,22)
  assert(deaths[2]==1 and not kills[1] and not feed[1].known)
  on_line('Ellis core dumped Other for 3 points.')
  assert(kills[1]==1 and feed[1].known and feed[1].confirmed==now)
  on_line('Ellis core dumped Other for 3 points.')
  on_death('Other',false,2,22)
  assert(kills[1]==1 and deaths[2]==1 and sounds==1)
  -- An old notice cannot credit a new life during a rapid respawn.
  players[2].life=23 now=11
  on_line('Ellis core dumped Other for 3 points.')
  on_death('Other',false,2,23)
  assert(kills[1]==1 and deaths[2]==2 and not feed[1].known)
  -- A notice just before its death is held for the matching life.
  players[2].life=24 now=14
  on_line('Ellis core dumped Other.')
  assert(kills[1]==1)
  on_death('Other',false,2,24)
  assert(kills[1]==2 and deaths[2]==3)
  players[2].life=25 now=17
  on_line('Ellis core dumped teammate Other! Boo! No points for that!')
  on_death('Other',false,2,25)
  assert(kills[1]==2 and feed[1].teamkill)
  players[2].life=26 now=20
  on_death('Other',false,2,26)
  on_line('Other committed suicide and lost 3 points.')
  assert(not kills[2] and feed[1].suicide)
  -- Shipped locale notices, including the Latin-1 byte spelling.
  players[2].life=27 now=23
  on_line('Ellis liess Other f\252r 3 Punkte in die Falle laufen.')
  on_death('Other',false,2,27)
  assert(kills[1]==3)
  on_line('Setzte Punktzahlen zur\252ck...')
  on_line('Ellis liess Other f\252r 3 Punkte in die Falle laufen.')
  assert(not kills[1] and not deaths[2])
  on_round_start() now=26
  on_death('Other',false,2,27)
  assert(deaths[2]==1)
  on_session_end()
  assert(next(kills)==nil and next(deaths)==nil and #feed==0)
  -- Ambiguous names and expired notices remain uncredited.
  players[3]={id=3,life=33,name='Ellis',own=false}
  on_line('Ellis core dumped Other.') on_death('Other',false,2,27)
  assert(not kills[1] and not kills[3])
  players[3]=nil players[2].life=28 now=30
  on_line('Ellis core dumped Other.') now=33 on_death('Other',false,2,28)
  assert(not kills[1])
  on_session_end()
  game.players,draw.time,sound.play=get_players,get_time,play
end
