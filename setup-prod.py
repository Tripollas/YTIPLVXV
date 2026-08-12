"""
Setup para producción de Fun Fun endb (versión Python).

Crea las tablas en Neon (Postgres) y puebla con datos de ejemplo.
No requiere Node.js, npm, ni bun — solo Python y psycopg2.

Uso:
    pip install psycopg2-binary python-dotenv
    python setup-prod.py
"""

import os
import sys
from datetime import datetime, timedelta

try:
    import psycopg2
    from psycopg2.extras import RealDictCursor
except ImportError:
    print("❌ Falta instalar dependencias.")
    print("   Ejecuta: pip install psycopg2-binary python-dotenv")
    sys.exit(1)

try:
    from dotenv import load_dotenv
    load_dotenv()
except ImportError:
    # python-dotenv es opcional; si no está, leemos .env manualmente
    env_path = os.path.join(os.path.dirname(__file__), ".env")
    if os.path.exists(env_path):
        with open(env_path, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line and "=" in line and not line.startswith("#"):
                    k, v = line.split("=", 1)
                    os.environ.setdefault(k.strip(), v.strip())


def get_connection():
    """Obtiene la URL de conexión desde variables de entorno o .env"""
    url = os.environ.get("DATABASE_URL") or os.environ.get("POSTGRES_URL")
    if not url:
        print("❌ No se encontró DATABASE_URL en variables de entorno ni en .env")
        print("   Crea un archivo .env con:")
        print('   DATABASE_URL=postgresql://neondb_owner:...@...')
        sys.exit(1)
    try:
        conn = psycopg2.connect(url)
        conn.autocommit = False
        return conn
    except Exception as e:
        print(f"❌ No se pudo conectar a la base de datos: {e}")
        sys.exit(1)


def create_tables(cur):
    """Crea las tablas Post, Comment, Vote si no existen"""
    print("📋 Creando tablas...")

    cur.execute("""
        CREATE TABLE IF NOT EXISTS "Post" (
            id TEXT PRIMARY KEY,
            author TEXT NOT NULL,
            "authorId" TEXT NOT NULL,
            "isAdmin" BOOLEAN NOT NULL DEFAULT FALSE,
            content TEXT NOT NULL,
            "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
            "updatedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
            likes INTEGER NOT NULL DEFAULT 0,
            dislikes INTEGER NOT NULL DEFAULT 0
        );
    """)

    cur.execute("""
        CREATE TABLE IF NOT EXISTS "Comment" (
            id TEXT PRIMARY KEY,
            "postId" TEXT NOT NULL,
            author TEXT NOT NULL,
            "authorId" TEXT NOT NULL,
            "isAdmin" BOOLEAN NOT NULL DEFAULT FALSE,
            content TEXT NOT NULL,
            "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
            CONSTRAINT "Comment_postId_fkey"
                FOREIGN KEY ("postId") REFERENCES "Post"(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS "Comment_postId_idx" ON "Comment"("postId");
        CREATE INDEX IF NOT EXISTS "Comment_createdAt_idx" ON "Comment"("createdAt");
    """)

    cur.execute("""
        CREATE TABLE IF NOT EXISTS "Vote" (
            id TEXT PRIMARY KEY,
            "postId" TEXT NOT NULL,
            "userId" TEXT NOT NULL,
            type TEXT NOT NULL,
            "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
            CONSTRAINT "Vote_postId_fkey"
                FOREIGN KEY ("postId") REFERENCES "Post"(id) ON DELETE CASCADE,
            CONSTRAINT "Vote_postId_userId_key"
                UNIQUE ("postId", "userId")
        );
        CREATE INDEX IF NOT EXISTS "Vote_postId_idx" ON "Vote"("postId");
    """)

    cur.execute('CREATE INDEX IF NOT EXISTS "Post_createdAt_idx" ON "Post"("createdAt");')
    cur.execute('CREATE INDEX IF NOT EXISTS "Post_isAdmin_idx" ON "Post"("isAdmin");')

    print("✅ Tablas creadas (Post, Comment, Vote)")


def check_existing_data(cur):
    """Verifica si ya hay datos para no duplicar"""
    cur.execute('SELECT COUNT(*) FROM "Post";')
    return cur.fetchone()[0]


def gen_id(prefix=""):
    """Genera un ID similar a los cuid() de Prisma"""
    import secrets
    import time
    return f"{prefix}{int(time.time() * 1000):x}{secrets.token_hex(6)}"


def seed_data(cur):
    """Puebla con datos de ejemplo"""
    print("🌱 Poblando con datos de ejemplo...")

    now = datetime.utcnow()
    hour = timedelta(hours=1)

    # ===== Post del Admin (siempre primero) =====
    admin_post_id = gen_id("cm")
    cur.execute("""
        INSERT INTO "Post" (id, author, "authorId", "isAdmin", content, "createdAt", likes, dislikes)
        VALUES (%s, %s, %s, %s, %s, %s, %s, %s)
    """, (
        admin_post_id,
        "Admin",
        "admin",
        True,
        "¡Bienvenidos a Fun Fun endb! Esta es la primera publicación oficial. Pulgar arriba si te gusta el amarillo.",
        now - hour * 3,
        12,
        0,
    ))

    # Comentarios del admin post
    admin_comment_id = gen_id("cm")
    cur.execute("""
        INSERT INTO "Comment" (id, "postId", author, "authorId", "isAdmin", content, "createdAt")
        VALUES (%s, %s, %s, %s, %s, %s, %s)
    """, (
        admin_comment_id,
        admin_post_id,
        "Admin",
        "admin",
        True,
        "Recuerda ser respetuoso en los comentarios. ¡Diviértanse!",
        now - hour * 2,
    ))

    anon_comment_id = gen_id("cm")
    cur.execute("""
        INSERT INTO "Comment" (id, "postId", author, "authorId", "isAdmin", content, "createdAt")
        VALUES (%s, %s, %s, %s, %s, %s, %s)
    """, (
        anon_comment_id,
        admin_post_id,
        "Anónimo-Curioso-Tigre-42",
        "guest_seed_1",
        False,
        "¡Me encanta el diseño amarillo!",
        now - hour * 1,
    ))

    # Votos del admin post (12 likes)
    for i in range(12):
        cur.execute("""
            INSERT INTO "Vote" (id, "postId", "userId", type, "createdAt")
            VALUES (%s, %s, %s, %s, %s)
        """, (
            gen_id("cm"),
            admin_post_id,
            f"seed_voter_admin_{i}",
            "like",
            now - hour * 2 + timedelta(minutes=i),
        ))

    # ===== Post de Carlos =====
    carlos_post_id = gen_id("cm")
    cur.execute("""
        INSERT INTO "Post" (id, author, "authorId", "isAdmin", content, "createdAt", likes, dislikes)
        VALUES (%s, %s, %s, %s, %s, %s, %s, %s)
    """, (
        carlos_post_id,
        "Carlos",
        "guest_seed_2",
        False,
        "Ayer me comí algo raro y hoy amanecí con hambre otra vez. ¿Alguien más le pasa?",
        now - hour * 8,
        5,
        1,
    ))

    carlos_comment_id = gen_id("cm")
    cur.execute("""
        INSERT INTO "Comment" (id, "postId", author, "authorId", "isAdmin", content, "createdAt")
        VALUES (%s, %s, %s, %s, %s, %s, %s)
    """, (
        carlos_comment_id,
        carlos_post_id,
        "Anónimo-Valiente-Loro-7",
        "guest_seed_3",
        False,
        "Jajaja a mí todo el tiempo.",
        now - hour * 7,
    ))

    for i in range(5):
        cur.execute("""
            INSERT INTO "Vote" (id, "postId", "userId", type, "createdAt")
            VALUES (%s, %s, %s, %s, %s)
        """, (gen_id("cm"), carlos_post_id, f"seed_voter_carlos_l_{i}", "like", now - hour * 7))

    cur.execute("""
        INSERT INTO "Vote" (id, "postId", "userId", type, "createdAt")
        VALUES (%s, %s, %s, %s, %s)
    """, (gen_id("cm"), carlos_post_id, "seed_voter_carlos_d_1", "dislike", now - hour * 7))

    # ===== Post de Anónimo-Tranquilo-Búho-13 =====
    sofia_post_id = gen_id("cm")
    cur.execute("""
        INSERT INTO "Post" (id, author, "authorId", "isAdmin", content, "createdAt", likes, dislikes)
        VALUES (%s, %s, %s, %s, %s, %s, %s, %s)
    """, (
        sofia_post_id,
        "Anónimo-Tranquilo-Búho-13",
        "guest_seed_4",
        False,
        "El sol de hoy parece sacado de esta página. Todo amarillo.",
        now - hour * 1.5,
        8,
        2,
    ))

    for i in range(8):
        cur.execute("""
            INSERT INTO "Vote" (id, "postId", "userId", type, "createdAt")
            VALUES (%s, %s, %s, %s, %s)
        """, (gen_id("cm"), sofia_post_id, f"seed_voter_sofia_l_{i}", "like", now - hour * 1))

    for i in range(2):
        cur.execute("""
            INSERT INTO "Vote" (id, "postId", "userId", type, "createdAt")
            VALUES (%s, %s, %s, %s, %s)
        """, (gen_id("cm"), sofia_post_id, f"seed_voter_sofia_d_{i}", "dislike", now - hour * 1))

    print(f"✅ Datos insertados:")
    print(f"   - 3 publicaciones")
    print(f"   - 3 comentarios")
    print(f"   - 28 votos (12 + 6 + 10)")


def main():
    print("🚀 Fun Fun endb — Setup de producción (Python)")
    print("=" * 50)

    conn = get_connection()
    cur = conn.cursor(cursor_factory=RealDictCursor)

    try:
        # Verificar conexión
        cur.execute("SELECT 1")
        print("✅ Conexión exitosa a Neon")

        # Crear tablas
        create_tables(cur)

        # Verificar si ya hay datos
        existing = check_existing_data(cur)
        if existing > 0:
            print(f"\n⚠️  Ya hay {existing} publicaciones en la base de datos.")
            respuesta = input("   ¿Quieres borrarlas y re-crear con datos frescos? (s/N): ").strip().lower()
            if respuesta == "s":
                print("🧹 Borrando datos existentes...")
                cur.execute('DELETE FROM "Vote";')
                cur.execute('DELETE FROM "Comment";')
                cur.execute('DELETE FROM "Post";')
                seed_data(cur)
            else:
                print("✅ Manteniendo datos existentes. No se hicieron cambios.")
                return
        else:
            seed_data(cur)

        conn.commit()
        print("\n🎉 ¡Setup completo!")
        print("   Tu base de datos está lista para producción.")
        print("\n📌 Próximo paso: redeploy en Vercel.")

    except Exception as e:
        conn.rollback()
        print(f"\n❌ Error: {e}")
        sys.exit(1)
    finally:
        cur.close()
        conn.close()


if __name__ == "__main__":
    main()
