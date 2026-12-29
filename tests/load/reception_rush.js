import http from 'k6/http';
import { check, sleep } from 'k6';

const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';
const EVENT_SLUG = __ENV.EVENT_SLUG || 'rusdi-risa-2026';
const SAMPLE_CODE = __ENV.SAMPLE_SHORT_CODE || 'RR-482A';

export const options = {
  scenarios: {
    guest_qr_rush: {
      executor: 'ramping-vus',
      startVUs: 10,
      stages: [
        { duration: '1m', target: 150 },
        { duration: '3m', target: 500 },
        { duration: '1m', target: 0 },
      ],
      exec: 'guestGalleryFlow',
    },
    live_wall_snapshots: {
      executor: 'constant-vus',
      vus: 10,
      duration: '5m',
      exec: 'eventConfigFlow',
    },
  },
  thresholds: {
    http_req_failed: ['rate<0.01'],
    http_req_duration: ['p(99)<150'],
  },
};

export function guestGalleryFlow() {
  const ssrRes = http.get(`${BASE_URL}/p/${SAMPLE_CODE}`, {
    tags: { name: 'guest_ssr' },
  });
  check(ssrRes, {
    'ssr status ok or pending': (r) => r.status === 200 || r.status === 202,
    'ssr under 8KB': (r) => r.body && r.body.length < 8192,
  });

  const healthRes = http.get(`${BASE_URL}/healthz`, {
    tags: { name: 'healthz' },
  });
  check(healthRes, {
    'healthz 200': (r) => r.status === 200,
  });

  sleep(1);
}

export function eventConfigFlow() {
  const cfgRes = http.get(`${BASE_URL}/v1/events/${EVENT_SLUG}/config`, {
    tags: { name: 'event_config' },
  });
  check(cfgRes, {
    'config 200 or 404': (r) => r.status === 200 || r.status === 404,
  });

  sleep(3);
}
