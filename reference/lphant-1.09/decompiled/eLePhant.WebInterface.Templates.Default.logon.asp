<HTML>
	<head>
		<title>lphant <%=LBL_WEBINTERFACE%></title>
	</head>
	<BODY bgcolor="#d4d0cb">
		<center>
			<form name="FormLogin" method="get" action="/WebInterface/logon.asp" ID="Form1">
			<P><b><font face="Verdana, Arial, Helvetica, sans-serif" size="3">lphant <%=LBL_WEBINTERFACE%></font></b></P>
			<P><a href="http://www.lphant.com/" target=_blank><img src="/WebInterface/lphant.jpg" border="0"></a></P>
    		<table width="300" border="0" cellspacing="0" cellpadding="0" ID="Table1">
				<tr> 
					<td><b><font face="Verdana, Arial, Helvetica, sans-serif" size="2"><%=LBL_PASSWORD%>:</font></b></td>
					<td><b><font face="Verdana, Arial, Helvetica, sans-serif" size="2"><input type="password" name="psw" size="30" ID="Password1"></font></b></td>
				</tr>
			</table>
  			<br>
			<input type="submit" name="Submit" value="<%=LBL_LOGIN%>" ID="Submit1">
			</form>
		</center>
	</BODY>
</HTML>
