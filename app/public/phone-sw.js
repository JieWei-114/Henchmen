// Shows what the Mac tells, also while Henchmen is closed on the phone.
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));

self.addEventListener('push', (e) => {
  let news = {};
  try {
    news = e.data.json();
  } catch {
    // iOS takes the right away from an app that shows nothing
  }
  const { title, body, chat } = news;
  e.waitUntil(
    self.registration.showNotification(title || 'Henchmen', { body: body || 'Something is new', tag: chat || 'henchmen', icon: '/phone-icon.png', data: chat }),
  );
});

self.addEventListener('notificationclick', (e) => {
  e.notification.close();
  const chat = e.notification.data;
  e.waitUntil(
    self.clients.matchAll({ type: 'window' }).then(([open]) => {
      if (!open) return self.clients.openWindow(chat ? `/#chat=${chat}` : '/');
      if (chat) open.postMessage({ chat });
      return open.focus();
    }),
  );
});
