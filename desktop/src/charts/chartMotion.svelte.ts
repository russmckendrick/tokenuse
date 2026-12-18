// Keep the existing Overview preference when applying it to all particle skies.
const key = 'tokenuse.overview.motion';
let paused = $state(localStorage.getItem(key) === 'paused');

export const chartMotion = {
  get paused() { return paused; },
  toggle() {
    paused = !paused;
    localStorage.setItem(key, paused ? 'paused' : 'playing');
  }
};
