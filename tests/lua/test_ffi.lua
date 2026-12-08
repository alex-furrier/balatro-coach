-- LuaJIT FFI validation for libbalatro_coach cdylib.
local ffi = require("ffi")

ffi.cdef[[
void* balatro_coach_init(const char* weights_path);
char* balatro_coach_advise(void* handle, const char* request_json, uint32_t top_k);
void  balatro_coach_free_string(char* ptr);
void  balatro_coach_destroy(void* handle);
char* balatro_coach_last_error(void);
]]

local lib_path = os.getenv("BALATRO_COACH_LIB") or "target/release/libbalatro_coach.dylib"
local weights_path = os.getenv("BALATRO_COACH_WEIGHTS") or "/tmp/balatro-coach-onnx/balatro-coach-SP320M.onnx"
local lib = ffi.load(lib_path)

local function take_string(ptr)
  if ptr == nil then return nil end
  local s = ffi.string(ptr)
  lib.balatro_coach_free_string(ptr)
  return s
end

local function assert_ascii(label, s)
  assert(type(s) == "string" and #s > 0, label .. ": expected non-empty string")
  for i = 1, #s do
    local b = string.byte(s, i)
    assert(b >= 9 and b <= 126, string.format("%s: non-ASCII byte %d at %d", label, b, i))
  end
end

local function file_exists(path)
  local f = io.open(path, "rb")
  if f then f:close(); return true end
  return false
end

-- 1. ROUND_EVAL fast-path works even with a null policy handle
local round_eval_json = '{"phase":"ROUND_EVAL","snapshot_id":"ffi-re-1"}'
local re_out = take_string(lib.balatro_coach_advise(nil, round_eval_json, 3))
assert(re_out, "ROUND_EVAL failed: " .. tostring(take_string(lib.balatro_coach_last_error())))
assert_ascii("ROUND_EVAL", re_out)
assert(re_out:find('"status":"ok"', 1, true), "ROUND_EVAL missing status ok: " .. re_out)
assert(re_out:find('"cash_out"', 1, true), "ROUND_EVAL missing cash_out: " .. re_out)
print("PASS: ROUND_EVAL fast-path (null handle)")

-- 2. Invalid JSON returns null and populates balatro_coach_last_error()
local bad_out = take_string(lib.balatro_coach_advise(nil, "{not json", 3))
assert(bad_out == nil, "expected null for invalid JSON")
local err_msg = take_string(lib.balatro_coach_last_error())
assert_ascii("last_error", err_msg)
print("PASS: error reporting (" .. err_msg .. ")")

-- 3. ONNX Playing phase + 10 warm calls latency benchmark
if not file_exists(weights_path) then
  print("SKIP: ONNX weights not found at " .. weights_path)
  os.exit(0)
end

local handle = lib.balatro_coach_init(weights_path)
assert(handle ~= nil, "init failed: " .. tostring(take_string(lib.balatro_coach_last_error())))

local playing_json = table.concat({
  '{"phase":"Playing","snapshot_id":"ffi-play-1","blind":"bl_small",',
  '"requirement":300.0,"hands_left":4,"discards_left":3,"deck_count":44,',
  '"hand":[',
  '{"rank":"Ace","suit":"Spades"},{"rank":"K","suit":"Spades"},',
  '{"rank":"Q","suit":"Spades"},{"rank":"J","suit":"Spades"},',
  '{"rank":"10","suit":"Spades"},{"rank":"2","suit":"Hearts"},',
  '{"rank":"4","suit":"Clubs"},{"rank":"7","suit":"Diamonds"}',
  '],"jokers":[{"key":"j_joker"}]}'
})

local play_out = take_string(lib.balatro_coach_advise(handle, playing_json, 3))
assert(play_out, "Playing advise failed: " .. tostring(take_string(lib.balatro_coach_last_error())))
assert_ascii("Playing", play_out)
assert(play_out:find('"status":"ok"', 1, true), "Playing missing status ok: " .. play_out)
assert(play_out:find('"play"', 1, true), "Playing missing play action: " .. play_out)
print("PASS: Playing phase ONNX inference")

local runs = 10
local t0 = os.clock()
for _ = 1, runs do
  local s = take_string(lib.balatro_coach_advise(handle, playing_json, 3))
  assert(s and s:find('"status":"ok"', 1, true), "warm call failed")
end
local elapsed_ms = (os.clock() - t0) * 1000.0
local mean_ms = elapsed_ms / runs
print(string.format("PASS: %d warm FFI calls total=%.2f ms mean=%.2f ms/call", runs, elapsed_ms, mean_ms))

lib.balatro_coach_destroy(handle)
print("PASS: destroy handle cleanly")
