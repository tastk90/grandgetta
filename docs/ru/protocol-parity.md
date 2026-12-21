# Паритет протоколов — все 18 входящих

Автономная панель может создавать каждый протокол из таблицы ниже.
Новые/тяжёлые протоколы **выключены по умолчанию**; выключено —
ничего не генерируется и записи в конфиге движка нет (ноль RAM).
Всё полностью бесплатно, включая коммерческое использование.

## Создание входящих

Панель: страница **Протоколы** → включите нужные → заполните
хост / домен / пути сертификата → **Создать включённые входящие**.
Эквивалент в CLI:

```bash
grandgetta protocols gen \
  --users-file users.json --out-dir protocols \
  --host vpn.example.com --domain vpn.example.com \
  --cert /etc/letsencrypt/live/vpn.example.com/fullchain.pem \
  --key  /etc/letsencrypt/live/vpn.example.com/privkey.pem \
  --enable vless,vmess,shadowtls,anytls,naive,tuic,masque,mixed
```

Затем запустите движок со сгенерированным конфигом и
перезапускайте его после каждой перегенерации:

```bash
scripts/protocols-engines.sh sing-box   # закреплён + контрольная сумма, по требованию
sing-box run -c protocols/sing-box.json
scripts/protocols-engines.sh xray       # только для MASQUE
xray run -c protocols/xray-masque.json
```

Выходы (все `0600`, учётные данные в панели никогда не
показываются): `sing-box.json`, `sing-box-tun.json` (TUN изолирован,
чтобы его сбой не уронил остальные входящие), `xray-masque.json`,
`amneziawg/awg0.conf`, `mtproto.env`, экспорты пользователей в
`users/<name>/` (links.txt, sing-box.json, clash.yaml,
wireguard.conf, amneziawg.conf, masque-client.json),
маскированная сводка `summary.json`, файл учётных данных
`state.json`. Ссылки последней генерации автоматически добавляются
в подписку каждого пользователя.

Порты — это `port-base` (по умолчанию 31000) + фиксированное
смещение протокола (VLESS +0 … MTProto +16); сводка их перечисляет.
Открывайте в файрволе только включённые порты. UDP-протоколы не
работают на NAT-серверах без проброса UDP — там используйте TCP.

## Таблица

| Протокол | Движок | Нужно | Экспорт |
|---|---|---|---|
| VLESS + Reality | sing-box / Xray | — | ссылка, sing-box, Clash |
| VMess | sing-box / Xray | — (TLS опционально) | ссылка, sing-box, Clash |
| Trojan | sing-box / Xray | домен + сертификат | ссылка, sing-box, Clash |
| Shadowsocks 2022 | sing-box / Xray | — | ссылка, sing-box, Clash |
| ShadowTLS v3 | sing-box | — | sing-box, плагин Clash (ссылки не существует) |
| AnyTLS | sing-box | домен + сертификат | ссылка, sing-box, Clash |
| NaiveProxy | sing-box | домен + валидный сертификат | ссылка naive+https, sing-box |
| Hysteria2 | sing-box / Xray | UDP + сертификат | ссылка, sing-box, Clash |
| TUIC v5 | sing-box | UDP + сертификат | ссылка, sing-box, Clash |
| MASQUE (CONNECT-IP) | Xray 26.11.9+ | сертификат (UDP для HTTP/3, TCP для HTTP/2) | JSON клиента Xray (ссылки не существует) |
| WireGuard | endpoint sing-box | UDP | .conf, sing-box, Clash |
| AmneziaWG | модуль ядра / amneziawg-go | UDP + root | .conf (AmneziaVPN), Clash (Mihomo) |
| TUN | sing-box | root / CAP_NET_ADMIN | JSON sing-box |
| HTTP | sing-box | — | ссылка, sing-box, Clash |
| Mixed (HTTP+SOCKS) | sing-box | — | sing-box, Clash |
| SOCKS5 | sing-box | — | ссылка, sing-box, Clash |
| Tunnel (проброс порта) | direct в sing-box | фиксированная цель | нет (host:port) |
| MTProto | mtg | — | ссылка tg://proxy |

Важные замечания:

- **MASQUE** нет в sing-box 1.14 (появится в 1.15); Grandgetta
  запускает его на закреплённом Xray 26.11.9 — том же ядре, что и
  комплектный 3x-ui. Клиенту нужно приложение на Xray и
  экспортированный JSON.
- У **AmneziaWG** нет официального готового бинарника. Основной
  путь — модуль ядра (`awg-quick up awg0`, root); пользовательский
  `amneziawg-go` собирается из закреплённого исходника по
  требованию (`scripts/protocols-engines.sh amneziawg`). Параметры
  (Jc/Jmin/Jmax/S1/S2/H1–H4) генерируются один раз и общие для
  сервера и всех клиентских .conf — они должны совпадать.
- **TUN** захватывает трафик самого устройства и требует root. В
  режиме без root он отключён в панели с объяснением и никогда не
  показывается включённым фиктивно. `auto_route` выключен: ничего
  не захватывается, пока маршрутизация не настроена сознательно.
- У **Tunnel** нет аутентификации — любой, кто достиг порта,
  пробрасывается к фиксированной цели. Закройте файрволом или
  держите приватным.
- **MTProto** — один общий секрет FakeTLS (mtg): нет отдельной
  идентичности пользователя, учёта и лимита. Фронт — реальный сайт
  (`--mtproto-domain`, по умолчанию www.microsoft.com), не ваш домен.
- Клиенты **NaiveProxy** проверяют сертификат; самоподписанный
  работает только с клиентами sing-box, явно помеченными insecure.
- Обычные HTTP/SOCKS/Mixed без шифрования; только для отдельных приложений.

## Учёт, лимиты, срок — честно

В конфиги движков пишутся только **активные** пользователи:
исчерпавшие лимит, истёкшие или отключённые исключаются при каждой
перегенерации, поэтому ограничение переживает перезапуск движка.
Перегенерируйте после того, как `engine-sync` свернёт счётчики, и
перезапустите движок.

**Учёт** по пользователям зависит от движка, и панель честно
указывает это для каждого протокола вместо подразумеваемого
лимита, который не может работать:

- Входящие sing-box: в официальной сборке нет `v2ray_api`, поэтому
  счётчиков по пользователям нет. Лимит применяется при
  перегенерации по счётчикам движков, которые считают (Xray VLESS
  через `engine-sync`).
- MASQUE (Xray): счётчики по пользователям через локальный stats API.
- WireGuard / AmneziaWG: счётчики по пирам через `wg show` / `awg show`.
- TUN, Tunnel, MTProto: идентичности пользователя нет вообще.

## RAM

Панель в простое остаётся ~3 МиБ. Движки — отдельные процессы и
работают только для включённых протоколов: sing-box со всеми
TCP-входящими локально измерен ~61 МиБ RSS; меньше протоколов —
меньше расход. Загрузка только по требованию; при установке ничего
не скачивается.
