FROM ubuntu:24.04
RUN apt-get update \
  && apt-get install -y --no-install-recommends samba smbclient \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --no-create-home demo \
  && printf 'demo-password\ndemo-password\n' | smbpasswd -a -s demo
COPY smb.conf /etc/samba/smb.conf
EXPOSE 445
CMD ["smbd", "--foreground", "--no-process-group", "--debug-stdout"]
