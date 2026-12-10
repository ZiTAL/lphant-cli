using System;
using System.Collections;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Web;
using eLePhant.Types;
using eLePhant.eDonkey;

namespace eLePhant.WebInterface;

internal class CWebServerSession
{
	private string m_Cookie;

	private bool m_Validated;

	private Hashtable m_Variables;

	private DateTime m_LastReception;

	private CWebCacheServerConnection m_Connection;

	public DateTime LastReception => m_LastReception;

	public CWebServerSession(string path, string extension, string cookie, string queryString, CWebCacheServerConnection cnn)
	{
		m_Cookie = "";
		m_Validated = false;
		m_Variables = new Hashtable();
		Process(path, extension, cookie, queryString, cnn);
	}

	public void Process(string path, string extension, string cookie, string queryString, CWebCacheServerConnection cnn)
	{
		m_LastReception = DateTime.Now;
		lock (this)
		{
			m_Variables.Clear();
			if (queryString.Length > 0)
			{
				Regex regex = new Regex("(?<variable>\\w+)=(?<value>[^&$]+)");
				Match match = regex.Match(queryString);
				while (match.Success)
				{
					m_Variables.Add(match.Groups["variable"].ToString(), match.Groups["value"].ToString());
					match = match.NextMatch();
				}
			}
			string text = "gifpngjpgicobmp";
			m_Connection = cnn;
			if (m_Cookie != cookie)
			{
				m_Cookie = cookie;
				m_Validated = false;
				m_ReturnLogonScreen();
			}
			else if (text.IndexOf(extension) >= 0)
			{
				if (m_Validated || path == "lphant" || path == "favicon")
				{
					m_ReturnGenericImage(path, extension);
				}
				else
				{
					m_RedirectToLogon();
				}
			}
			else if (path.IndexOf("logon") >= 0)
			{
				if (m_Validated)
				{
					m_RedirectToMain();
				}
				else
				{
					m_ProcessLogonScreen(path);
				}
			}
			else if (!m_Validated)
			{
				m_RedirectToLogon();
			}
			else
			{
				m_ReturnGenericScreen(path, extension);
			}
		}
	}

	private void m_RedirectTo(string page)
	{
		byte[] bytes = Encoding.Default.GetBytes("302 Moved");
		string text = "HTTP/1.x 302 Found\r\n";
		text = text + "Location: /WebInterface/" + page + ".asp\r\n";
		text += "Content-Type:text/html\r\n";
		text = text + "Content-Length: " + bytes.Length + "\r\n";
		text += "Age: 0\r\n";
		text += "Cache-Control: no-cache\r\n";
		object obj = text;
		text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 9u, "\r\n");
		text += "Connection: keep-alive\r\n";
		text += "\r\n";
		byte[] bytes2 = Encoding.Default.GetBytes(text);
		MemoryStream memoryStream = new MemoryStream();
		memoryStream.Write(bytes2, 0, text.Length);
		memoryStream.Write(bytes, 0, bytes.Length);
		memoryStream.Seek(0L, SeekOrigin.Begin);
		m_Connection.SendPacket(memoryStream);
	}

	private void m_WriteNotFoundHeader(MemoryStream buffer, int length)
	{
		string text = "HTTP/1.x 404 Not Found\r\n";
		text += "Content-Type:text/html\r\n";
		text += "Age: 0\r\n";
		text = text + "Content-Length: " + length + "\r\n";
		object obj = text;
		text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 9u, "\r\n");
		text += "Connection: keep-alive\r\n";
		text += "\r\n";
		byte[] bytes = Encoding.Default.GetBytes(text);
		buffer.Write(bytes, 0, text.Length);
	}

	private string m_XmlEscape(string orgString)
	{
		string text = orgString.Replace("&", "&amp;");
		text = text.Replace("<", "&lt;");
		text = text.Replace(">", "&gt;");
		text = text.Replace("'", "&apos;");
		return text.Replace("\"", "&quot;");
	}

	private void m_WriteHeader(MemoryStream buffer, int length, bool setCookie, string contentType, bool gzip)
	{
		string text = "HTTP/1.x 200 ok\r\n";
		text = ((contentType.Length != 0) ? (text + "Content-Type: " + contentType + "\r\n") : (text + "Content-Type: text/html\r\n"));
		if (gzip)
		{
			text += "Content-Encoding: gzip\r\n";
		}
		text = text + "Content-Length: " + length + "\r\n";
		text += "Age: 0\r\n";
		text += "Cache-Control: no-cache\r\n";
		object obj = text;
		text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 9u, "\r\n");
		text += "Connection: keep-alive\r\n";
		if (setCookie)
		{
			text = text + "Set-Cookie: " + m_Cookie + "; path=/\r\n";
		}
		text += "\r\n";
		byte[] bytes = Encoding.Default.GetBytes(text);
		buffer.Write(bytes, 0, text.Length);
	}

	private void m_RedirectToMain()
	{
		m_RedirectTo("main");
	}

	private void m_RedirectToLogon()
	{
		m_RedirectTo("logon");
	}

	private void m_ProcessLogonScreen(string path)
	{
		if (m_Variables.Count > 0 && CKernel.InterfaceGateway[0].CheckPw((string)m_Variables["psw"]))
		{
			m_Validated = true;
			m_RedirectToMain();
		}
		else
		{
			m_ReturnLogonScreen();
		}
	}

	private void m_ReturnLogonScreen()
	{
		string s = m_BuildPage(CKernel.WebServer.GetTemplate("logon.asp"));
		byte[] bytes = Encoding.Default.GetBytes(s);
		MemoryStream memoryStream = new MemoryStream();
		m_WriteHeader(memoryStream, bytes.Length, setCookie: true, "", gzip: false);
		memoryStream.Write(bytes, 0, bytes.Length);
		memoryStream.Seek(0L, SeekOrigin.Begin);
		m_Connection.SendPacket(memoryStream);
	}

	private void m_ReturnGenericScreen(string path, string extension)
	{
		if (path == "list" && m_Variables.Count > 0)
		{
			m_ProcessFileAcctions();
		}
		if (path == "addlink" && m_Variables.Count > 0)
		{
			m_ProcessFileAcctions();
		}
		if (path == "status" && m_Variables.Count > 0)
		{
			m_ProcessGeneralActions();
		}
		if (path == "servers" && m_Variables.Count > 0)
		{
			m_ProcessServerActions();
		}
		if (path == "preferences" && m_Variables.Count > 0)
		{
			m_ProcessPreferences();
		}
		string text = m_BuildPage(CKernel.WebServer.GetTemplate(path + "." + extension));
		byte[] array;
		if (extension == "xml" || extension == "xsl")
		{
			UTF8Encoding uTF8Encoding = new UTF8Encoding();
			array = uTF8Encoding.GetBytes(text);
		}
		else
		{
			array = Encoding.Default.GetBytes(text);
		}
		bool gzip = false;
		if (array.Length > 1300)
		{
			CLog.Log(Constants.Log.Verbose, "Compressed from " + array.Length);
			Compresion compresion = new Compresion(array, CompressionType.GZip);
			array = compresion.ToArray;
			gzip = true;
			CLog.Log(Constants.Log.Verbose, "Compressed to " + array.Length);
		}
		MemoryStream memoryStream = new MemoryStream();
		if (text != "404 NOT FOUND")
		{
			m_WriteHeader(contentType: (!(extension == "xml") && !(extension == "xsl")) ? "text/html" : "application/xml", buffer: memoryStream, length: array.Length, setCookie: false, gzip: gzip);
		}
		else
		{
			m_WriteNotFoundHeader(memoryStream, array.Length);
		}
		memoryStream.Write(array, 0, array.Length);
		memoryStream.Seek(0L, SeekOrigin.Begin);
		CLog.Log(Constants.Log.Verbose, "Sent: " + path);
		m_Connection.SendPacket(memoryStream);
	}

	private void m_ReturnGenericImage(string name, string extension)
	{
		byte[] image = CKernel.WebServer.GetImage(name);
		if (image == null)
		{
			MemoryStream memoryStream = new MemoryStream();
			m_WriteNotFoundHeader(memoryStream, 0);
			memoryStream.Write(image, 0, image.Length);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			m_Connection.SendPacket(memoryStream);
		}
		else
		{
			string contentType = "image/" + extension;
			MemoryStream memoryStream = new MemoryStream();
			m_WriteHeader(memoryStream, image.Length, setCookie: false, contentType, gzip: false);
			memoryStream.Write(image, 0, image.Length);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			CLog.Log(Constants.Log.Verbose, "Sent: " + name);
			m_Connection.SendPacket(memoryStream);
		}
	}

	private void m_ProcessGeneralActions()
	{
		if (!m_Variables.ContainsKey("action"))
		{
			return;
		}
		string text = (string)m_Variables["action"];
		string str;
		if ((str = text) != null)
		{
			str = string.IsInterned(str);
			if ((object)str == "connect")
			{
				CKernel.InterfaceGateway[0].ConnectToaServer();
			}
		}
	}

	private void m_ProcessServerActions()
	{
		if (m_Variables.ContainsKey("addip") && m_Variables.ContainsKey("addport"))
		{
			string text = HttpUtility.UrlDecode((string)m_Variables["addip"]);
			string text2 = HttpUtility.UrlDecode((string)m_Variables["addport"]);
			if (text.Length > 0 && text2.Length > 0)
			{
				CKernel.InterfaceGateway[0].DownloadElink("ed2k://|server|" + text + "|" + text2 + "|/", stopped: false);
				return;
			}
		}
		if (m_Variables.ContainsKey("srvlist"))
		{
			string text3 = HttpUtility.UrlDecode((string)m_Variables["srvlist"]);
			if (text3.Length > 0)
			{
				CKernel.InterfaceGateway[0].DownloadServerList(text3);
				return;
			}
		}
		if (!m_Variables.ContainsKey("action") || !m_Variables.ContainsKey("srv") || !m_Variables.ContainsKey("pt"))
		{
			return;
		}
		string text4 = (string)m_Variables["action"];
		string value = (string)m_Variables["srv"];
		string value2 = (string)m_Variables["pt"];
		string str;
		if ((str = text4) == null)
		{
			return;
		}
		str = string.IsInterned(str);
		if ((object)str != "connect")
		{
			if ((object)str != "delete")
			{
				if ((object)str != "prlo")
				{
					if ((object)str != "prno")
					{
						if ((object)str == "prhi")
						{
							CKernel.InterfaceGateway[0].SetServerPriority(Convert.ToUInt32(value), Convert.ToUInt16(value2), Constants.ServerPriority.High);
						}
					}
					else
					{
						CKernel.InterfaceGateway[0].SetServerPriority(Convert.ToUInt32(value), Convert.ToUInt16(value2), Constants.ServerPriority.Normal);
					}
				}
				else
				{
					CKernel.InterfaceGateway[0].SetServerPriority(Convert.ToUInt32(value), Convert.ToUInt16(value2), Constants.ServerPriority.Low);
				}
			}
			else
			{
				CKernel.InterfaceGateway[0].DeleteServer(Convert.ToUInt32(value), Convert.ToUInt16(value2));
			}
		}
		else
		{
			CKernel.InterfaceGateway[0].ConnectToServer(Convert.ToUInt32(value), Convert.ToUInt16(value2));
		}
	}

	private void m_ProcessFileAcctions()
	{
		if (!m_Variables.ContainsKey("action") && !m_Variables.ContainsKey("elink"))
		{
			return;
		}
		string text = (string)m_Variables["action"];
		foreach (string key in m_Variables.Keys)
		{
			if (key.IndexOf("id") == 0)
			{
				string text3 = (string)m_Variables[key];
				if (text3.Length == 32)
				{
					switch (text)
					{
					case "res":
						CKernel.InterfaceGateway[0].ResumeFile(text3);
						break;
					case "stp":
						CKernel.InterfaceGateway[0].StopFile(text3);
						break;
					case "can":
						CKernel.InterfaceGateway[0].CancelFile(text3);
						break;
					case "doprhi":
						CKernel.InterfaceGateway[0].SetFileDownloadPrioriry(text3, Constants.Priority.High);
						break;
					case "doprlo":
						CKernel.InterfaceGateway[0].SetFileDownloadPrioriry(text3, Constants.Priority.Low);
						break;
					case "doprno":
						CKernel.InterfaceGateway[0].SetFileDownloadPrioriry(text3, Constants.Priority.Normal);
						break;
					}
				}
			}
			else if (key == "elink")
			{
				CKernel.InterfaceGateway[0].DownloadElink(HttpUtility.UrlDecode((string)m_Variables["elink"]), stopped: false);
			}
		}
	}

	private void m_ProcessPreferences()
	{
		InterfacePreferences config = CKernel.InterfaceGateway[0].GetConfig();
		if (!m_Variables.ContainsKey("PRF_EnableWebcache"))
		{
			config.EnableWebCache = false;
		}
		foreach (string key in m_Variables.Keys)
		{
			switch (key)
			{
			case "PRF_UserName":
				config.UserName = HttpUtility.UrlDecode((string)m_Variables[key]);
				continue;
			case "PRF_MaxDownloadRate":
				config.maxDownloadRate = (float)Convert.ToDouble(m_Variables[key]);
				continue;
			case "PRF_MaxUploadRate":
				config.maxUploadRate = (float)Convert.ToDouble(m_Variables[key]);
				continue;
			case "PRF_TCPPort":
				config.TCPPort = Convert.ToUInt16(m_Variables[key]);
				continue;
			case "PRF_UDPPort":
				config.UDPPort = Convert.ToUInt16(m_Variables[key]);
				continue;
			case "PRF_MAXCONN":
				config.maxConnexions = Convert.ToInt32(m_Variables[key]);
				continue;
			case "PRF_MAXSOURCES":
				config.maxSources = Convert.ToInt32(m_Variables[key]);
				continue;
			case "PRF_VIEWSHARED":
				if ((string)m_Variables[key] == "PRF_Nobody")
				{
					config.AllowViewShared = Constants.AllowViewShared.Nobody;
					continue;
				}
				break;
			}
			if (key == "PRF_VIEWSHARED" && (string)m_Variables[key] == "PRF_Friends")
			{
				config.AllowViewShared = Constants.AllowViewShared.Friends;
				continue;
			}
			if (key == "PRF_VIEWSHARED" && (string)m_Variables[key] == "PRF_All")
			{
				config.AllowViewShared = Constants.AllowViewShared.All;
				continue;
			}
			if (key == "PRF_EnableWebcache" && (string)m_Variables[key] == "1")
			{
				config.EnableWebCache = true;
				continue;
			}
			switch (key)
			{
			case "PRF_WebcacheName":
				config.WebCacheName = HttpUtility.UrlDecode((string)m_Variables[key]);
				break;
			case "PRF_WebcachePort":
				config.WebCachePort = Convert.ToUInt16(m_Variables[key]);
				break;
			case "PRF_RemPass":
				config.RemoteControlPassword = HttpUtility.UrlDecode((string)m_Variables[key]);
				break;
			case "PRF_SharedFolders1":
				config.sharedFolders[0] = HttpUtility.UrlDecode((string)m_Variables[key]);
				break;
			case "PRF_SharedFolders2":
			{
				string text4 = HttpUtility.UrlDecode((string)m_Variables[key]);
				string[] array3 = text4.Split(new char[1] { '\n' });
				string text5 = config.sharedFolders[0];
				config.sharedFolders = new string[array3.Length + 1];
				config.sharedFolders[0] = text5;
				int num2 = 1;
				string[] array2 = array3;
				foreach (string text6 in array2)
				{
					config.sharedFolders[num2] = text6.Replace("\r", "");
					num2++;
				}
				break;
			}
			case "PRF_TempFolders":
			{
				string text2 = HttpUtility.UrlDecode((string)m_Variables[key]);
				string[] array = text2.Split(new char[1] { '\n' });
				config.TempFolders = new string[array.Length];
				int num = 0;
				string[] array2 = array;
				foreach (string text3 in array2)
				{
					config.TempFolders[num] = text3.Replace("\r", "");
					num++;
				}
				break;
			}
			}
		}
		CKernel.InterfaceGateway[0].SetConfig(config);
	}

	private string m_BuildPreferences(string var)
	{
		string text = "";
		InterfacePreferences config = CKernel.InterfaceGateway[0].GetConfig();
		switch (var)
		{
		case "UserName":
			text = config.UserName;
			break;
		case "MaxDownloadRate":
			text = config.maxDownloadRate.ToString();
			break;
		case "MaxUploadRate":
			text = config.maxUploadRate.ToString();
			break;
		case "TCPPort":
			text = config.TCPPort.ToString();
			break;
		case "UDPPort":
			text = config.UDPPort.ToString();
			break;
		case "MAXCONN":
			text = config.maxConnexions.ToString();
			break;
		case "MAXSOURCES":
			text = config.maxSources.ToString();
			break;
		case "SharedFolders1":
			text = config.sharedFolders[0];
			break;
		case "TempFolders":
		{
			text = "";
			for (int i = 0; i < config.TempFolders.Length; i++)
			{
				text = text + config.TempFolders[i] + "\r\n";
			}
			break;
		}
		case "SharedFolders2":
			text = "";
			if (config.sharedFolders.Length > 1)
			{
				for (int j = 1; j < config.sharedFolders.Length; j++)
				{
					text = text + config.sharedFolders[j] + "\r\n";
				}
			}
			break;
		case "AllChecked":
			text = ((config.AllowViewShared != Constants.AllowViewShared.All) ? "" : "selected");
			break;
		case "FriendsChecked":
			text = ((config.AllowViewShared != Constants.AllowViewShared.Friends) ? "" : "selected");
			break;
		case "NobodyChecked":
			text = ((config.AllowViewShared != 0) ? "" : "selected");
			break;
		case "EnableWebcache":
			text = ((!config.EnableWebCache) ? "" : "checked");
			break;
		case "WebcacheName":
			text = config.WebCacheName;
			break;
		case "WebcachePort":
			text = config.WebCachePort.ToString();
			break;
		case "RemotePass":
			text = config.RemoteControlPassword;
			break;
		}
		return HttpUtility.HtmlEncode(text);
	}

	private string m_BuildServersList(string variable)
	{
		InterfaceServer[] serverList = CKernel.InterfaceGateway[0].GetServerList();
		string text = "";
		string text2 = "";
		InterfaceServer[] array = serverList;
		foreach (InterfaceServer interfaceServer in array)
		{
			text2 = variable;
			text2 = text2.Replace("SEVERNAME", HttpUtility.HtmlEncode(interfaceServer.Name));
			text2 = text2.Replace("ADDRESS", interfaceServer.IP + ":" + interfaceServer.Port);
			text2 = text2.Replace("FAILED", interfaceServer.FailedConnections.ToString());
			text2 = text2.Replace("ID", interfaceServer.ID.ToString());
			text2 = text2.Replace("PORT", interfaceServer.Port.ToString());
			text2 = text2.Replace("FILES", interfaceServer.Files.ToString());
			text2 = text2.Replace("USERS", interfaceServer.Users.ToString());
			text2 = text2.Replace("SELLO", (interfaceServer.Priority == Constants.ServerPriority.Low) ? "selected" : "");
			text2 = text2.Replace("SELNO", (interfaceServer.Priority == Constants.ServerPriority.Normal) ? "selected" : "");
			text2 = text2.Replace("SELHI", (interfaceServer.Priority == Constants.ServerPriority.High) ? "selected" : "");
			text += text2;
		}
		return text;
	}

	private string m_BuildUploadsList(string variable)
	{
		InterfaceClient[] uploadingSources = CKernel.InterfaceGateway[0].GetUploadingSources();
		string text = "";
		string text2 = "";
		InterfaceClient[] array = uploadingSources;
		foreach (InterfaceClient interfaceClient in array)
		{
			text2 = variable;
			text2 = text2.Replace("NAME", HttpUtility.HtmlEncode(interfaceClient.Name));
			text2 = text2.Replace("FILE", HttpUtility.HtmlEncode(interfaceClient.UpFileName));
			text2 = text2.Replace("SPEED", interfaceClient.UploadSpeed + "KB/s");
			text2 = ((interfaceClient.UploadedBytes >= 1048576) ? text2.Replace("UPLOADED", ((float)interfaceClient.UploadedBytes / 1048576f).ToString("0.00") + " MB") : text2.Replace("UPLOADED", (interfaceClient.UploadedBytes / 1024).ToString("0.00") + " KB"));
			text2 = text2.Replace("STATUS", "");
			text2 = text2.Replace("SOFTWARE", interfaceClient.Software);
			float num = 100f;
			if (interfaceClient.Software == "eDonkeyHybrid")
			{
				num = 1000f;
			}
			string newValue = ((float)interfaceClient.Version / num).ToString("0.00");
			text2 = text2.Replace("VERSION", newValue);
			text2 = text2.Replace("WEBCACHESERVER", HttpUtility.HtmlEncode(interfaceClient.WebCache));
			text += text2;
		}
		return text;
	}

	private string m_BuildPage(string template)
	{
		Regex regex = new Regex("<%=(?<variable>.[^%]+)%>", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
		ArrayList arrayList = new ArrayList();
		Match match = regex.Match(template);
		while (match.Success)
		{
			string text = match.Groups["variable"].ToString();
			if (!arrayList.Contains(text))
			{
				arrayList.Add(text);
			}
			match = match.NextMatch();
		}
		foreach (string item in arrayList)
		{
			string text3 = "";
			if (item == "Cookie")
			{
				text3 = m_Cookie;
			}
			else if (item == "lphantVersion")
			{
				text3 = CKernel.InterfaceGateway[0].Version;
			}
			else if (item.Substring(0, 4) == "LBL_")
			{
				text3 = HttpUtility.HtmlEncode(CKernel.WebServer.WebGlobalization[item]);
			}
			else
			{
				switch (item)
				{
				case "sortField":
					text3 = ((!m_Variables.ContainsKey("sort")) ? "transferred" : ((string)m_Variables["sort"]));
					break;
				case "sortType":
					text3 = ((!m_Variables.ContainsKey("type")) ? "number" : ((string)m_Variables["type"]));
					break;
				case "sortOrder":
					text3 = ((!m_Variables.ContainsKey("order")) ? "descending" : ((string)m_Variables["order"]));
					break;
				case "NotSortOrder":
				{
					string text5 = ((!m_Variables.ContainsKey("order")) ? "descending" : ((string)m_Variables["order"]));
					text3 = ((!(text5 == "descending")) ? "descending" : "ascending");
					break;
				}
				case "speedup":
				{
					GlobalStatus globalStatus5 = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = globalStatus5.UploadSpeed.ToString();
					break;
				}
				case "speeddown":
				{
					GlobalStatus globalStatus4 = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = globalStatus4.DowloadSpeed.ToString();
					break;
				}
				case "speedavgdown":
				{
					GlobalStatus globalStatus6 = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = globalStatus6.AvgDownSpeed.ToString();
					break;
				}
				case "serverstatus":
				{
					GlobalStatus globalStatus2 = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = HttpUtility.HtmlEncode(globalStatus2.ServerName);
					break;
				}
				case "myid":
				{
					GlobalStatus globalStatus = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = globalStatus.UserID.ToString();
					break;
				}
				case "serverfiles":
				{
					GlobalStatus globalStatus3 = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = globalStatus3.ServerFiles.ToString();
					break;
				}
				case "serverusers":
				{
					GlobalStatus globalStatus7 = CKernel.InterfaceGateway[0].GetGlobalStatus();
					text3 = globalStatus7.ServerUsers.ToString();
					break;
				}
				case "lastLogMessage":
					text3 = HttpUtility.HtmlEncode(CKernel.LastLogMessage);
					break;
				default:
					if (item.Length > 7 && item.Substring(0, 7) == "<!--srv")
					{
						text3 = m_BuildServersList(item);
					}
					else if (item.Length > 7 && item.Substring(0, 7) == "<!--upl")
					{
						text3 = m_BuildUploadsList(item);
					}
					else if (item.Length > 5 && item.Substring(0, 5) == "<file")
					{
						InterfaceFile[] downloadFileList = CKernel.InterfaceGateway[0].GetDownloadFileList();
						string text4 = item;
						foreach (InterfaceFile interfaceFile in downloadFileList)
						{
							if (interfaceFile == null)
							{
								break;
							}
							text4 = item.Replace("FILENAME", m_XmlEscape(interfaceFile.Name));
							text4 = text4.Replace("FILEHASH", interfaceFile.strHash);
							text4 = text4.Replace("FILESIZE", interfaceFile.Size.ToString());
							text4 = text4.Replace("TRANSFERRED", interfaceFile.BytesDownloaded.ToString());
							text4 = text4.Replace("USEFULLSOURCES", interfaceFile.nValidSources.ToString());
							text4 = text4.Replace("SOURCES", interfaceFile.nSources.ToString());
							text4 = text4.Replace("SPEED", interfaceFile.DownSpeed.ToString());
							text4 = text4.Replace("CATEGORY", interfaceFile.Category);
							text4 = text4.Replace("STATE", interfaceFile.Status.ToString());
							text4 = text4.Replace("PROGRESS", ((interfaceFile.Size - interfaceFile.RemainingBytes) * 100 / interfaceFile.Size).ToString());
							text4 = text4.Replace("DOWNLOADING", interfaceFile.nTransferringSources.ToString());
							text4 = text4.Replace("REMAINING", interfaceFile.RemainingBytes.ToString());
							string newValue = "";
							switch (interfaceFile.DownloadPriority)
							{
							case Constants.Priority.High:
								newValue = CKernel.WebServer.WebGlobalization["LBL_HIGH"];
								break;
							case Constants.Priority.Normal:
								newValue = CKernel.WebServer.WebGlobalization["LBL_NORMAL"];
								break;
							case Constants.Priority.Low:
								newValue = CKernel.WebServer.WebGlobalization["LBL_LOW"];
								break;
							}
							text4 = text4.Replace("PRIORITY", newValue);
							string newValue2 = "?";
							if (interfaceFile.DownSpeed > 0.3f)
							{
								TimeSpan timeSpan = TimeSpan.FromSeconds((float)(interfaceFile.RemainingBytes / 1024) / interfaceFile.DownSpeed);
								if (timeSpan.Days <= 99)
								{
									newValue2 = ((timeSpan.Days <= 0) ? "" : (timeSpan.Days + "d "));
									object obj = newValue2;
									newValue2 = string.Concat(obj, timeSpan.Hours, "h ", timeSpan.Minutes, "m");
								}
							}
							text4 = text4.Replace("ESTIMATED", newValue2);
							text3 = text3 + text4 + "\r\n";
						}
					}
					else
					{
						text3 = m_BuildPreferences(item);
					}
					break;
				}
			}
			template = template.Replace("<%=" + item + "%>", text3);
		}
		return template;
	}
}
