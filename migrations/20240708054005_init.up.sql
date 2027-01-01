-- Единая схема: комментарии всех таблиц — одна колонка comments JSONB (массив объектов).

CREATE TABLE users (
    id         SERIAL        PRIMARY KEY,
    email      TEXT          NOT NULL UNIQUE,
    username   TEXT          NOT NULL UNIQUE,
    password   TEXT          NOT NULL,
    img        VARCHAR(255),
    status     TEXT[]        NOT NULL,
    comments   JSONB         NOT NULL DEFAULT '[]',
    created_at TIMESTAMPTZ   NOT NULL,
    updated_at TIMESTAMPTZ
);

INSERT INTO users (email, username, password, status, created_at)
VALUES ('admin@gmail.com', 'admin', '$argon2id$v=19$m=19456,t=2,p=1$U2s4afnopEIJaNzB4lbGiQ$IK9IAEGxULryFnlXU0p+B4dyTZKGJ8SHeWzu6LxYyWA', ARRAY['admin'], NOW());
INSERT INTO users (email, username, password, status, created_at)
VALUES ('one@example.com', 'one', '$argon2id$v=19$m=19456,t=2,p=1$U2s4afnopEIJaNzB4lbGiQ$IK9IAEGxULryFnlXU0p+B4dyTZKGJ8SHeWzu6LxYyWA', ARRAY['simply'], NOW());
INSERT INTO users (email, username, password, status, created_at)
VALUES ('two@example.com', 'two', '$argon2id$v=19$m=19456,t=2,p=1$U2s4afnopEIJaNzB4lbGiQ$IK9IAEGxULryFnlXU0p+B4dyTZKGJ8SHeWzu6LxYyWA', ARRAY['simply'], NOW());
INSERT INTO users (email, username, password, status, created_at)
VALUES ('three@example.com', 'three', '$argon2id$v=19$m=19456,t=2,p=1$U2s4afnopEIJaNzB4lbGiQ$IK9IAEGxULryFnlXU0p+B4dyTZKGJ8SHeWzu6LxYyWA', ARRAY['simply'], NOW());

CREATE TABLE article (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    title       VARCHAR(255) NOT NULL UNIQUE,
    description TEXT,
    img         VARCHAR(255),
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE products (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    title       VARCHAR(255) NOT NULL,
    description TEXT,
    categories  TEXT[],
    cts         TEXT[],
    amount      JSON,
    price       JSON,
    img         VARCHAR(255),
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE purchases (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    product_id  INTEGER      NOT NULL,
    categories  TEXT[],
    amount      JSON,
    price       JSON,
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id)    REFERENCES users(id),
    FOREIGN KEY (product_id) REFERENCES products(id)
);
CREATE TABLE provision_d (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    title       VARCHAR(255) NOT NULL UNIQUE,
    description TEXT,
    st_date     DATE,
    en_date     DATE,
    s_dates     DATE[],
    e_dates     DATE[],
    dates       DATE[],
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE provision_h (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    title       VARCHAR(255) NOT NULL UNIQUE,
    description TEXT,
    st_hour     TIMESTAMP,
    en_hour     TIMESTAMP,
    s_hours     TIMESTAMP[],
    e_hours     TIMESTAMP[],
    hours       TIMESTAMP[],
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE booking (
    id             SERIAL       PRIMARY KEY,
    user_id        INTEGER      NOT NULL,
    provision_d_id INTEGER,
    provision_h_id INTEGER,
    title          VARCHAR(255) NOT NULL UNIQUE,
    description    TEXT,
    st_date        DATE,
    en_date        DATE,
    st_hour        TIMESTAMP,
    en_hour        TIMESTAMP,
    completed      BOOLEAN      NOT NULL DEFAULT false,
    comments       JSONB        NOT NULL DEFAULT '[]',
    created_at     TIMESTAMPTZ  NOT NULL,
    updated_at     TIMESTAMPTZ,
    FOREIGN KEY (user_id)        REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (provision_d_id) REFERENCES provision_d(id) ON DELETE CASCADE,
    FOREIGN KEY (provision_h_id) REFERENCES provision_h(id) ON DELETE CASCADE
);
CREATE TABLE schedule (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    title       VARCHAR(255) NOT NULL UNIQUE,
    description TEXT,
    st_hour     TIMESTAMP,
    en_hour     TIMESTAMP,
    hours       TIMESTAMP[],
    occupied    TIMESTAMP[],
    places      INTEGER[],
    non_places  INTEGER[],
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE recording (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    to_schedule INTEGER      NOT NULL,
    record_d    DATE,
    record_h    TIMESTAMP,
    places      INTEGER[],
    tickets     JSON,
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id)     REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (to_schedule) REFERENCES schedule(id) ON DELETE CASCADE
);
CREATE TABLE groups (
    id          SERIAL       PRIMARY KEY,
    user_id     INTEGER      NOT NULL,
    title       VARCHAR(255) NOT NULL UNIQUE,
    description TEXT,
    img         TEXT,
    completed   BOOLEAN      NOT NULL DEFAULT false,
    comments    JSONB        NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ  NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE subscriptions (
    id           SERIAL       PRIMARY KEY,
    user_id      INTEGER      NOT NULL,
    title        VARCHAR(255) NOT NULL UNIQUE,
    description  TEXT,
    to_user      INTEGER,
    to_group     INTEGER,
    dialogue     TEXT         UNIQUE,
    additionally JSON         NOT NULL,
    completed    BOOLEAN      NOT NULL DEFAULT false,
    created_at   TIMESTAMPTZ  NOT NULL,
    updated_at   TIMESTAMPTZ,
    -- comments последней колонкой: repository читает поля по позициям
    comments     JSONB        NOT NULL DEFAULT '[]',
    FOREIGN KEY (user_id)  REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (to_user)  REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (to_group) REFERENCES groups(id) ON DELETE CASCADE
);
CREATE TABLE chat_public (
    id         SERIAL      PRIMARY KEY,
    user_id    INTEGER     NOT NULL,
    joined     TEXT,
    came_out   TEXT,
    message    TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE chat_room (
    id         SERIAL      PRIMARY KEY,
    user_id    INTEGER     NOT NULL,
    joined     TEXT,
    came_out   TEXT,
    message    TEXT,
    room       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE chat_groups (
    id         SERIAL      PRIMARY KEY,
    user_id    INTEGER     NOT NULL,
    joined     TEXT,
    came_out   TEXT,
    dialogue   INTEGER[],
    message    TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE slider (
    id          SERIAL      PRIMARY KEY,
    user_id     INTEGER     NOT NULL,
    to_product  INTEGER,
    title       JSON,
    description JSON,
    img         JSON,
    completed   BOOLEAN     NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id)    REFERENCES users(id)    ON DELETE CASCADE,
    FOREIGN KEY (to_product) REFERENCES products(id) ON DELETE CASCADE
);
CREATE TABLE collections (
    id          SERIAL      PRIMARY KEY,
    user_id     INTEGER     NOT NULL,
    to_product  INTEGER,
    img         JSON,
    completed   BOOLEAN     NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL,
    updated_at  TIMESTAMPTZ,
    FOREIGN KEY (user_id)    REFERENCES users(id)    ON DELETE CASCADE,
    FOREIGN KEY (to_product) REFERENCES products(id) ON DELETE CASCADE
);
-- Общий рейтинг для любых таблиц: tab — имя сущности, key — id записи (TEXT, как у комментариев).
-- Одна оценка на (tab, key, user_id): повторный голос — upsert.
CREATE TABLE ratings (
    id         SERIAL       PRIMARY KEY,
    tab        TEXT         NOT NULL,
    key        TEXT         NOT NULL,
    user_id    INTEGER      NOT NULL,
    value      SMALLINT     NOT NULL CHECK (value BETWEEN 1 AND 5),
    created_at TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ,
    UNIQUE (tab, key, user_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
-- UNIQUE-индекс (tab, key, user_id) уже покрывает выборки по (tab, key) — отдельный индекс не нужен.