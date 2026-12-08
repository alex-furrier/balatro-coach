-- Headless LuaJIT tests for mod/BalatroCoach/native.lua and native_worker.lua.
local native = assert(dofile("mod/BalatroCoach/native.lua"))

local function file_exists(path)
  local f = io.open(path, "rb")
  if f then f:close(); return true end
  return false
end

local function make_channel(batches)
  local b_idx, cur, q = 0, {}, {}
  return {
    clear = function() cur = {}; q = {} end,
    push = function(_, v) table.insert(q, v) end,
    pop = function()
      if #cur > 0 then return table.remove(cur, 1) end
      if #q > 0 then return table.remove(q, 1) end
      return nil
    end,
    demand = function()
      if #q > 0 then return table.remove(q, 1) end
      b_idx = b_idx + 1
      local b = batches and batches[b_idx]
      if not b then return "__quit__" end
      cur = {}
      for i = 1, #b do cur[i] = b[i] end
      return table.remove(cur, 1)
    end,
  }
end

-- 1. Path resolution across OSX, Windows, and Linux
local osx_lib, osx_w = native.resolve_paths("/mods/BalatroCoach/", "OSX")
assert(osx_lib == "/mods/BalatroCoach/native/libbalatro_coach.dylib", "OSX lib: " .. tostring(osx_lib))
assert(osx_w == "/mods/BalatroCoach/native/balatro-coach-SP320M.onnx", "OSX weights: " .. tostring(osx_w))
local osx2_lib = native.resolve_paths("/mods/BalatroCoach", "OS X")
assert(osx2_lib == "/mods/BalatroCoach/native/libbalatro_coach.dylib", "OS X lib: " .. tostring(osx2_lib))

local win_lib = native.resolve_paths("C:/Mods/BalatroCoach", "Windows")
assert(win_lib == "C:/Mods/BalatroCoach/native/balatro_coach.dll", "Windows lib: " .. tostring(win_lib))

local lin_lib = native.resolve_paths("/home/deck/Mods/BalatroCoach", "Linux")
assert(lin_lib == "/home/deck/Mods/BalatroCoach/native/libbalatro_coach.so", "Linux lib: " .. tostring(lin_lib))
print("PASS: resolve_paths (OSX, Windows, Linux)")

-- 2. Graceful fallback when native files are missing
local channels = {}
love = {
  thread = {
    getChannel = function(name)
      channels[name] = channels[name] or make_channel()
      return channels[name]
    end,
    newThread = function() return { start = function() end } end,
  },
}
local ok_init = native.init("/nonexistent/balatro-coach-dir")
assert(ok_init == false and native.is_available() == false, "expected fallback when native files missing")
assert(native.submit("{}") == false and native.poll() == nil, "inactive native should no-op")
native.shutdown()
print("PASS: graceful fallback when native files missing")

-- 3. native_worker.lua syntax/loading + error path
local worker_chunk = assert(loadfile("mod/BalatroCoach/native_worker.lua"))
channels["req_err"] = make_channel()
channels["res_err"] = make_channel()
worker_chunk("/nonexistent/libbalatro_coach.dylib", "/nonexistent/model.onnx", "req_err", "res_err")
local err_msg = channels["res_err"]:pop()
assert(err_msg and err_msg:find('"status":"error"', 1, true), "expected JSON error: " .. tostring(err_msg))
print("PASS: native_worker.lua loads and reports init/load errors cleanly")

-- 4. End-to-end mock love.thread channel loop with real cdylib + ONNX weights
local lib_path = os.getenv("BALATRO_COACH_LIB") or "target/release/libbalatro_coach.dylib"
local weights_path = os.getenv("BALATRO_COACH_WEIGHTS") or "/tmp/balatro-coach-onnx/balatro-coach-SP320M.onnx"
if not (file_exists(lib_path) and file_exists(weights_path)) then
  print("SKIP: real cdylib or ONNX weights not found")
  os.exit(0)
end

local stale_json = '{"phase":"Playing","snapshot_id":"stale-1"}'
local playing_json = table.concat({
  '{"phase":"Playing","snapshot_id":"native-e2e-1","blind":"bl_small",',
  '"requirement":300.0,"hands_left":4,"discards_left":3,"deck_count":44,',
  '"hand":[',
  '{"rank":"Ace","suit":"Spades"},{"rank":"K","suit":"Spades"},',
  '{"rank":"Q","suit":"Spades"},{"rank":"J","suit":"Spades"},',
  '{"rank":"10","suit":"Spades"},{"rank":"2","suit":"Hearts"},',
  '{"rank":"4","suit":"Clubs"},{"rank":"7","suit":"Diamonds"}',
  '],"jokers":[{"key":"j_joker"}]}'
})

channels["req_e2e"] = make_channel({ { stale_json, playing_json }, { "__quit__" } })
channels["res_e2e"] = make_channel()
worker_chunk(lib_path, weights_path, "req_e2e", "res_e2e")

local out = channels["res_e2e"]:pop()
assert(out and out:find('"status":"ok"', 1, true), "expected status ok: " .. tostring(out))
assert(out:find('"play"', 1, true), "expected play action: " .. tostring(out))
assert(out:find('native-e2e-1', 1, true), "expected latest snapshot scored: " .. tostring(out))
assert(channels["res_e2e"]:pop() == nil, "stale request should have been drained")
print("PASS: native_worker.lua end-to-end mock channel loop with real cdylib + ONNX")
