<html>
	<head>
		<meta http-equiv="Content-Type" content="text/html; charset=utf-8">
<title></title>
	</head>
	<body bgcolor="#D4D0CB">
		<form action="preferences.asp" method="get">
			<P><%=LBL_NICK%>: <INPUT id=PRF_UserName type=text value="<%=UserName%>" name=PRF_UserName></P>
			<P><%=LBL_MAXDOWNSPEED%>: <INPUT id=PRF_MaxDownloadRate type=text value="<%=MaxDownloadRate%>" size=1 name=PRF_MaxDownloadRate>&nbsp;<%=LBL_MAXUPSPEED%>
				:<INPUT id=PRF_MaxUploadRate type=text value="<%=MaxUploadRate%>" size=1 name=PRF_MaxUploadRate></P>
			<P><%=LBL_TCPPORT%>: <INPUT id=PRF_TCPPort type=text value="<%=TCPPort%>" size=3 name=PRF_TCPPort>&nbsp;<%=LBL_UDPPORT%>
				: <INPUT id=PRF_UDPPort type=text value="<%=UDPPort%>" size=4 name=PRF_UDPPort></P>
			<P><%=LBL_MAXCONNECTIONS%>: <INPUT id=PRF_MAXCONN type=text value="<%=MAXCONN%>" size=3 name=PRF_MAXCONN>&nbsp;<%=LBL_MAXSOURCESPERFILE%>
				: <INPUT id=PRF_MAXSOURCES type=text value="<%=MAXSOURCES%>" size=3 name=PRF_MAXSOURCES></P>
			<P><%=LBL_DOWNFOLDER%>: <INPUT id=PRF_SharedFolders1 type=text value="<%=SharedFolders1%>" size=36 name=PRF_SharedFolders1></P>
			<P><%=LBL_TEMPFOLDER%>: <TEXTAREA id="PRF_TempFolders" name="PRF_TempFolders" rows="2" cols="29"><%=TempFolders%></TEXTAREA></P>
			<P><%=LBL_SHAREDFOLDERS%>: <TEXTAREA id="PRF_SharedFolders2" name="PRF_SharedFolders2" rows="2" cols="26"><%=SharedFolders2%></TEXTAREA></P>
			<P><%=LBL_VIEWSHARED%>:
			<select name="PRF_VIEWSHARED" id="select">
				<option value="PRF_All" <%=AllChecked%>><%=LBL_ALL%></option>
				<option value="PRF_Friends" <%=FriendsChecked%>><%=LBL_FRIENDS%></option>
				<option value="PRF_Nobody" <%=NobodyChecked%>><%=LBL_NOBODY%></option>
			</select>
 			<P><%=LBL_ENABLEWEBCACHE%>:<INPUT id="PRF_EnableWebcache" type="checkbox" name="PRF_EnableWebcache" value="1" <%=EnableWebcache%>></P>
			<P><%=LBL_WEBCACHENAME%>: <INPUT id=PRF_WebcacheName type=text value="<%=WebcacheName%>" name=PRF_WebcacheName></P>
			<P><%=LBL_WEBCACHEPORT%>: <INPUT id=PRF_WebcachePort type=text value="<%=WebcachePort%>" size=3 name=PRF_WebcachePort></P>
			<P><%=LBL_REMOTECONTROL_PASSWORD%>: <INPUT id="PRF_RemPass" type="password" name="PRF_RemPass" type=password value="<%=RemotePass%>"></P>
			<P><INPUT id="Submit1" type="submit" value="<%=LBL_ACCEPT%>" name="Submit1"></P>
		</form>
	</body>
</html>
