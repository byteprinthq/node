# Another host to fetch from and save to: SFTP on 22, FTP with TLS on 21, S3 on 9000. Only for tests, started by far.sh.
FROM alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
RUN apk add --no-cache openssh-server openssh-keygen openssh-sftp-server vsftpd rclone openssl && ssh-keygen -A && adduser -D somebody && mkdir -p /home/somebody/old /srv/s3/box
RUN openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 30 -subj /CN=far -keyout /etc/far.key -out /etc/far.crt 2>/dev/null
RUN printf 'listen=YES\nlocal_enable=YES\nwrite_enable=NO\nchroot_local_user=YES\nallow_writeable_chroot=YES\nssl_enable=YES\nforce_local_logins_ssl=NO\nforce_local_data_ssl=NO\nrsa_cert_file=/etc/far.crt\nrsa_private_key_file=/etc/far.key\nrequire_ssl_reuse=NO\nssl_ciphers=HIGH\npasv_min_port=30000\npasv_max_port=30010\nseccomp_sandbox=NO\nbackground=NO\n' > /etc/vsftpd/vsftpd.conf
RUN sed -i 's/^#\?PasswordAuthentication.*/PasswordAuthentication yes/' /etc/ssh/sshd_config
