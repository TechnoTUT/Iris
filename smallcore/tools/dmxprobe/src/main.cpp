// DMX512 timing probe for an ESP32-DevKitC.
//
// Connect the signal before the RS-485 transceiver (3.3 V, Duo header pin 6) to
// GPIO4, and the grounds. Never connect the RS-485 lines (A, B) here.
//
// Serial commands (115200 baud):
//   m  measure the signal on GPIO4
//   l  count level changes on GPIO4 for 200 ms
//   d  print the first pulse widths on GPIO4
//   c  self check: send a known 250000 baud frame on GPIO18 and measure it
//      (needs no wiring)
#include <Arduino.h>
#include <soc/gpio_struct.h>

static const int INPUT_PIN = 4;
static const int CHECK_PIN = 18;
static const uint32_t CYCLES_PER_US = 240;
static const size_t MAX_EDGES = 6000;

static uint32_t edgeAt[MAX_EDGES];  // cycle count of each level change
static uint8_t edgeLevel[MAX_EDGES];  // level after the change

static inline uint32_t level(int pin) { return (GPIO.in >> pin) & 1; }

// Records the level changes from the start of a break (a low of 60 us or
// more). Returns the number of edges, 0 if no break was seen.
static size_t IRAM_ATTR capture(int pin, void (*start)()) {
  portMUX_TYPE mux = portMUX_INITIALIZER_UNLOCKED;
  size_t n = 0;
  portENTER_CRITICAL(&mux);
  if (start) start();
  const uint32_t t0 = ESP.getCycleCount();
  const uint32_t giveUp = 120000u * CYCLES_PER_US;  // 120 ms
  uint32_t last = level(pin), lowSince = t0;
  bool found = false;
  while (!found && ESP.getCycleCount() - t0 < giveUp) {
    const uint32_t now = ESP.getCycleCount(), v = level(pin);
    if (v == last) continue;
    if (v == 0) {
      lowSince = now;
    } else if (last == 0 && now - lowSince >= 60 * CYCLES_PER_US) {
      edgeAt[0] = lowSince;
      edgeLevel[0] = 0;
      edgeAt[1] = now;
      edgeLevel[1] = 1;
      n = 2;
      found = true;
    }
    last = v;
  }
  // Until the line is idle for 1 ms, or the next break.
  uint32_t changed = ESP.getCycleCount();
  const uint32_t begin = changed;
  while (found && n < MAX_EDGES &&
         ESP.getCycleCount() - changed < 1000 * CYCLES_PER_US &&
         ESP.getCycleCount() - begin < 30000u * CYCLES_PER_US) {
    const uint32_t now = ESP.getCycleCount(), v = level(pin);
    if (v == last) continue;
    if (v == 1 && now - changed >= 60 * CYCLES_PER_US) break;
    edgeAt[n] = now;
    edgeLevel[n] = v;
    n++;
    changed = now;
    last = v;
  }
  portEXIT_CRITICAL(&mux);
  return n;
}

static float us(uint32_t cycles) { return (float)cycles / CYCLES_PER_US; }

// Level at `at` cycles, searching forward from edge *i.
static int levelAt(uint32_t at, size_t n, size_t *i) {
  while (*i + 1 < n && (int32_t)(at - edgeAt[*i + 1]) >= 0) (*i)++;
  return edgeLevel[*i];
}

static void report(size_t n) {
  if (n < 4) {
    Serial.println("no break seen (a low of 60 us or more)");
    return;
  }
  Serial.printf("edges %u\n", (unsigned)n);
  Serial.printf("break %.2f us, mark after break %.2f us\n",
                us(edgeAt[1] - edgeAt[0]), us(edgeAt[2] - edgeAt[1]));
  // Bit time from all pulses of up to 10 bits after the mark after break.
  double sum = 0, bits = 0;
  float shortest = 1e9;
  for (size_t i = 3; i < n; i++) {
    const float d = us(edgeAt[i] - edgeAt[i - 1]);
    const int k = (int)(d / 3.92f + 0.5f);
    if (k >= 1 && k <= 9) {
      sum += d;
      bits += k;
      if (k == 1 && d < shortest) shortest = d;
    }
  }
  if (bits == 0) return;
  const float bit = (float)(sum / bits);
  Serial.printf("bit %.3f us = %.0f baud (%+.2f %% from 250000), shortest %.3f us\n",
                bit, 1e6f / bit, (4.0f / bit - 1.0f) * 100.0f, shortest);
  // Decode: each slot is a low start bit, 8 data bits, 2 high stop bits.
  const uint32_t bitCycles = (uint32_t)(bit * CYCLES_PER_US);
  size_t i = 2, slots = 0, framing = 0;
  Serial.print("first slots:");
  size_t e = 2;  // the falling edge of the first start bit
  while (e < n) {
    if (edgeLevel[e] != 0) {
      e++;
      continue;
    }
    const uint32_t start = edgeAt[e];
    i = e;
    uint8_t value = 0;
    for (int b = 0; b < 8; b++)
      value |= levelAt(start + bitCycles * (b + 1) + bitCycles / 2, n, &i) << b;
    if (!levelAt(start + bitCycles * 9 + bitCycles / 2, n, &i)) framing++;
    if (slots < 9) Serial.printf(" %u", value);
    slots++;
    const uint32_t stop = start + bitCycles * 9 + bitCycles / 2;
    while (e < n && (int32_t)(edgeAt[e] - stop) <= 0) e++;
  }
  Serial.printf("\nslots %u (with the start code), framing errors %u\n",
                (unsigned)slots, (unsigned)framing);
}

// A short frame: break of about 100 us, then start code and 8 slots.
static void sendCheckFrame() {
  Serial2.write((uint8_t)0);  // at 90909 baud: 99 us low
  Serial2.flush();
  Serial2.updateBaudRate(250000);
  static const uint8_t frame[] = {0, 1, 2, 4, 8, 16, 32, 64, 128};
  Serial2.write(frame, sizeof frame);
}

// The UART is set up and fed on core 0: its interrupt must not be on the core
// that captures with interrupts off.
static void sendTask(void *) {
  Serial2.begin(90909, SERIAL_8N2, -1, CHECK_PIN);
  gpio_set_direction((gpio_num_t)CHECK_PIN, GPIO_MODE_INPUT_OUTPUT);
  pinMatrixOutAttach(CHECK_PIN, U2TXD_OUT_IDX, false, false);
  delay(30);
  sendCheckFrame();
  Serial2.flush();
  delay(200);
  Serial2.end();
  vTaskDelete(nullptr);
}

static void selfCheck() {
  xTaskCreatePinnedToCore(sendTask, "send", 4096, nullptr, 5, nullptr, 0);
  delay(10);  // the line is set up and idle; the frame follows in 20 ms
  report(capture(CHECK_PIN, nullptr));
  delay(300);
}

// What is on the line at all, over 200 ms.
static void lineStats() {
  const uint32_t t0 = ESP.getCycleCount();
  uint32_t last = level(INPUT_PIN), lowSince = t0, longestLow = 0;
  uint32_t changes = 0, samples = 0, high = 0;
  while (ESP.getCycleCount() - t0 < 200000u * CYCLES_PER_US) {
    const uint32_t v = level(INPUT_PIN), now = ESP.getCycleCount();
    samples++;
    high += v;
    if (v != last) {
      changes++;
      if (v == 0) lowSince = now;
      else if (now - lowSince > longestLow) longestLow = now - lowSince;
      last = v;
    }
  }
  Serial.printf("changes %u in 200 ms, high %.1f %%, longest low %.1f us\n",
                (unsigned)changes, 100.0f * high / samples, us(longestLow));
}

// The first 24 pulse widths on the line, whatever the signal is (up to 2 s).
static void rawPulses() {
  const uint32_t t0 = ESP.getCycleCount();
  uint32_t last = level(INPUT_PIN), at = t0;
  int n = -1;
  float w[24];
  uint8_t lv[24];
  while (n < 24 && ESP.getCycleCount() - t0 < 2000000u * CYCLES_PER_US) {
    const uint32_t v = level(INPUT_PIN), now = ESP.getCycleCount();
    if (v == last) continue;
    if (n >= 0) {
      w[n] = us(now - at);
      lv[n] = last;
    }
    n++;
    at = now;
    last = v;
  }
  Serial.print("pulses (level:us):");
  for (int i = 0; i < n; i++) Serial.printf(" %d:%.1f", lv[i], w[i]);
  Serial.println();
}

void setup() {
  Serial.begin(115200);
  pinMode(INPUT_PIN, INPUT_PULLUP);
  Serial.println("\ndmxprobe: m = measure GPIO4, c = self check");
}

void loop() {
  if (!Serial.available()) return;
  switch (Serial.read()) {
    case 'm':
      report(capture(INPUT_PIN, nullptr));
      break;
    case 'd':
      rawPulses();
      break;
    case 'l':
      lineStats();
      break;
    case 'c':
      selfCheck();
      break;
  }
}
