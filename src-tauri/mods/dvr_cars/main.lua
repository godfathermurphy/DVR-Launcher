local FILE = "cars.json"
local cars = {}
local latin = false

local function textOf(value, fallback)
  if type(value) == "string" and value ~= "" then return value end
  return fallback
end

local function readKey(text)
  if type(text) ~= "string" or not text:find("^0[xX]%x+$") then return nil end
  local key = math.tointeger(tonumber(text))
  if key == 0 then return nil end
  return key
end

local function readCars()
  cars = {}
  local text = vh.read_file(FILE)
  if not text then return end
  local data = vh.json.decode(text)
  if type(data) ~= "table" or type(data.cars) ~= "table" then return end
  for _, c in ipairs(data.cars) do
    if type(c) == "table" and type(c.car) == "string" and c.car ~= "" then
      cars[#cars + 1] = {car = c.car, name = textOf(c.name, c.car), latin = textOf(c.latin, c.car), key = readKey(c.key)}
    end
  end
end

local function label(c)
  local name = latin and c.latin or c.name
  if name == c.car then return name end
  return name .. " (" .. c.car .. ")"
end

local function keyOf(c)
  local ok, key, kind = pcall(vh.find_model, c.car)
  if ok and key and kind == "vehicle" then return key end
  return c.key
end

local function me() return vh.native("PLAYER::PLAYER_PED_ID") end

local function spawn(c)
  local key = keyOf(c)
  if not key then return vh.notify("DVR Cars: no model key for " .. c.car) end
  local p = me()
  if not p then return end
  local at = vh.native("ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS", p, {x = 0, y = 5, z = 0})
  local v = vh.spawn_vehicle(key, at, vh.native("ENTITY::GET_ENTITY_HEADING", p))
  if not v then return vh.notify("DVR Cars: the game refused " .. c.car .. " (ViceHook.log says why)") end
  vh.native("PED::SET_PED_INTO_VEHICLE", p, v, -1)
  vh.notify("DVR Cars: " .. label(c))
end

local page = vh.page("DVR Cars")

local function build()
  page:clear()
  if #cars == 0 then page:info("No cars yet: name one in DVR Launcher") end
  for _, c in ipairs(cars) do
    page:action(label(c), function() spawn(c) end)
  end
end

readCars()
local settings = vh.settings({
  {key = "latin", label = "English names", default = false},
}, function(key, value)
  if key == "latin" then
    latin = value
    build()
  end
end)
latin = settings.latin
build()
