# Publicar una web en Cloudflare Pages con un dominio de dev.ar

Guía reproducible del despliegue realizado para SoundAven el 22 de diciembre de 2026 (hora de México).

## Resultado

| Concepto | Valor |
| --- | --- |
| Proyecto Cloudflare Pages | `soundaven` |
| URL de Pages | https://soundaven.pages.dev/ |
| Subdominio público | https://soundaven.dev.ar/ |
| Proveedor de DNS | dev.ar |
| Registro DNS | CNAME, sin proxy |
| Destino | `soundaven.pages.dev` |
| HTTPS | Activo y comprobado |
| Hosting | Cloudflare Pages, carga directa, sin contratar un plan de pago |

El repositorio del proyecto sigue privado. Se publicaron únicamente los archivos de la web estática, no los instaladores ni el controlador de Windows.

## 1. Preparar la web

Para SoundAven, la web está en `web/` y se compila con Vite. Desde la raíz del repositorio:

```bash
cd web
npm ci
npm run build
```

Verifica que exista `web/dist/index.html` (o `dist/index.html` si sigues dentro de `web/`). El directorio generado contiene HTML, CSS, JavaScript, fuentes e imágenes. No subas la raíz del repositorio, `.git`, `.env`, claves privadas ni binarios experimentales.

En Windows, desde `web/`, puedes empaquetar el contenido:

```powershell
Compress-Archive -Path .\dist\* -DestinationPath .\soundaven-site.zip
```

En Linux, desde `web/`:

```bash
(cd dist && zip -r ../soundaven-site.zip .)
```

El ZIP debe contener `index.html` en su raíz. Si vuelves a generar el paquete, usa un nombre nuevo o elimina únicamente el ZIP anterior después de verificarlo.

## 2. Publicar la web en Cloudflare Pages

1. Entra en [Cloudflare Dashboard](https://dash.cloudflare.com/).
2. Selecciona la cuenta donde alojarás el proyecto.
3. Abre **Compute → Workers & Pages → Create application**.
4. En la pantalla de creación, selecciona **Continue to Pages** (flujo Pages, no Workers).
5. En la sección de carga directa de archivos estáticos, pulsa **Get started**.
6. Escribe el nombre del proyecto, por ejemplo `soundaven`. Cloudflare comprueba si está disponible y muestra la URL asignada.
7. Selecciona **Create project**.
8. Sube el ZIP de la web compilada. Espera a que aparezca la confirmación de que todos los archivos se cargaron correctamente.
9. Pulsa **Deploy site**.
10. Cuando aparezca **Success! Your project is deployed**, abre la URL asignada. Para SoundAven fue https://soundaven.pages.dev/.

No es necesario conectar el repositorio privado a Cloudflare para este método.

## 3. Reservar un subdominio en dev.ar

1. Inicia sesión en [el panel de dev.ar](https://home.dev.ar/dashboard).
2. Verifica que la cuenta esté activa y que haya espacios libres.
3. Si ya tienes otro espacio pendiente, entra en ese espacio y pulsa **Verificar ahora**. Dev.ar permite un solo espacio pendiente simultáneamente. No elimines ni cambies el DNS de un sitio existente solo para reservar otro.
4. Cuando el panel indique **Funcionando**, pulsa **Agregar espacio**.
5. Busca `soundaven` (sin escribir `.dev.ar`), o el nombre de tu nuevo proyecto.
6. Si aparece **Disponible**, pulsa **Agregar espacio** y comprueba que el dominio figure en el panel.

En el caso de SoundAven, se reservaron dos espacios de cinco en total; el portafolio anterior quedó intacto y quedaron tres espacios libres.

## 4. Registrar el dominio personalizado en Cloudflare

Antes de cambiar el DNS, registra el dominio en Pages:

1. En **Workers & Pages**, abre el proyecto `soundaven`.
2. Entra en la pestaña **Custom domains**.
3. Pulsa **Set up a custom domain**.
4. Escribe `soundaven.dev.ar` y pulsa **Continue**.
5. En **Setup Method**, elige **My DNS provider** y **Begin CNAME setup**.
6. Cloudflare mostrará el nombre y destino del registro CNAME. Conserva esos datos.

No elijas **Cloudflare DNS / Begin DNS transfer**. Dev.ar conserva el control del DNS y permite un registro A o CNAME por espacio; no hace falta transferir los nameservers.

## 5. Configurar el CNAME desde dev.ar

Regresa a dev.ar y abre **únicamente** el espacio nuevo.

En la sección **DNS directo → A / CNAME**, ingresa el destino de Cloudflare:

| Campo | Valor |
| --- | --- |
| Espacio | `soundaven.dev.ar` |
| Tipo | CNAME (dev.ar lo detecta al ingresar un dominio) |
| Destino | `soundaven.pages.dev` |

Escribe el destino sin `https://`, sin barras y sin rutas. Pulsa **Actualizar DNS** y confirma que el panel indique **DNS cambiado (Registro tipo CNAME, sin proxy)**.

## 6. Activar y verificar HTTPS

1. Vuelve a Cloudflare Pages → **Custom domains** y pulsa **Check DNS records** en la configuración del dominio nuevo.
2. Espera a que Cloudflare muestre **Active** y **SSL enabled**. La propagación puede tardar; no vuelvas a cambiar el registro mientras está pendiente.
3. Abre https://soundaven.dev.ar/ y verifica que se cargue la página correcta mediante HTTPS, sin advertencias.
4. Regresa a dev.ar, abre el espacio nuevo y pulsa **Verificar ahora**. El panel debe decir **El dominio responde bien** y **Funcionando**.
5. Comprueba que los demás espacios sigan funcionando.

### Verificación desde terminal

Windows (PowerShell):

```powershell
Resolve-DnsName soundaven.dev.ar -Type CNAME -Server 1.1.1.1
curl.exe -I https://soundaven.dev.ar/
```

Linux:

```bash
dig @1.1.1.1 soundaven.dev.ar CNAME +short
curl -I https://soundaven.dev.ar/
```

El CNAME debe apuntar a `soundaven.pages.dev`. HTTPS debe responder con estado 200 y un certificado válido. No uses `curl -k` para pasar por alto errores de certificado.

En el despliegue de SoundAven se comprobó que ambos dominios devolvían HTML idéntico, HTTPS devolvía 200 con verificación TLS correcta, Cloudflare indicaba **Active / SSL enabled**, y dev.ar confirmaba **Funcionando**.

## 7. Actualizar la página posteriormente

Cada vez que cambie la web, recompila y empaqueta el contenido de `dist/`. En Cloudflare Pages abre el **mismo** proyecto, selecciona **Create deployment**, elige el entorno de producción, carga el ZIP actualizado y verifica las dos URL. No necesitas reservar otro dominio ni cambiar el CNAME. Este proyecto usa carga directa; los commits de GitHub no desencadenan despliegues automáticos.

## Solución de problemas

| Síntoma | Qué revisar |
| --- | --- |
| No puedo agregar otro espacio | Verifica el dominio anterior en dev.ar; solo se permite un pendiente. |
| El CNAME todavía no aparece | Espera la propagación; revisa el destino exacto y el registro público. |
| Cloudflare dice Inactive o Pending | Completa la configuración CNAME y solicita **Check DNS records**. |
| Hay DNS pero HTTPS falla | Espera la emisión del certificado. No desactives la validación HTTPS. |
| La página devuelve 404 | Comprueba que `index.html` esté en la raíz del paquete y que el dominio se registró en el proyecto Pages correcto. |
| No se actualiza la web al hacer push | La carga directa requiere crear un nuevo despliegue manual. |

Dev.ar indica que envía una confirmación de continuidad cada tres meses; responde a ese correo dentro de diez días para conservar los espacios.

## Referencias

- [Cloudflare Pages: carga directa](https://developers.cloudflare.com/pages/get-started/direct-upload/)
- [Cloudflare Pages: dominios personalizados](https://developers.cloudflare.com/pages/configuration/custom-domains/)
- [Panel de dev.ar](https://home.dev.ar/dashboard)
